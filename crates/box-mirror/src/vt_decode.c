#include <CoreFoundation/CoreFoundation.h>
#include <CoreMedia/CoreMedia.h>
#include <CoreVideo/CoreVideo.h>
#include <VideoToolbox/VideoToolbox.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    CMVideoFormatDescriptionRef fmt;
    VTDecompressionSessionRef session;
    uint32_t *out_buf;
    size_t out_cap;
    int width;
    int height;
    int has_frame;
} VtDecoder;

static void vt_output_callback(
    void *decompressionOutputRefCon,
    void *sourceFrameRefCon,
    OSStatus status,
    VTDecodeInfoFlags infoFlags,
    CVImageBufferRef imageBuffer,
    CMTime presentationTimeStamp,
    CMTime presentationDuration
) {
    (void)sourceFrameRefCon;
    (void)infoFlags;
    (void)presentationTimeStamp;
    (void)presentationDuration;

    if (status != noErr || imageBuffer == NULL) {
        return;
    }

    VtDecoder *dec = (VtDecoder *)decompressionOutputRefCon;
    if (CVPixelBufferLockBaseAddress(imageBuffer, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) {
        return;
    }

    if (!CVPixelBufferIsPlanar(imageBuffer)) {
        size_t w_sz = CVPixelBufferGetWidth(imageBuffer);
        size_t h_sz = CVPixelBufferGetHeight(imageBuffer);
        size_t bpr = CVPixelBufferGetBytesPerRow(imageBuffer);
        const uint8_t *base = (const uint8_t *)CVPixelBufferGetBaseAddress(imageBuffer);

        if (base != NULL && w_sz > 0 && h_sz > 0 && w_sz <= 16384 && h_sz <= 16384 && bpr >= w_sz * 4) {
            size_t needed = w_sz * h_sz;
            if (needed <= SIZE_MAX / sizeof(uint32_t) && needed > dec->out_cap) {
                uint32_t *nb = (uint32_t *)realloc(dec->out_buf, needed * sizeof(uint32_t));
                if (nb != NULL) {
                    dec->out_buf = nb;
                    dec->out_cap = needed;
                }
            }

            if (dec->out_buf != NULL && dec->out_cap >= needed) {
                int w = (int)w_sz;
                int h = (int)h_sz;
                for (int y = 0; y < h; y++) {
                    memcpy(dec->out_buf + (size_t)y * w_sz, base + (size_t)y * bpr, w_sz * 4);
                }
                dec->width = w;
                dec->height = h;
                dec->has_frame = 1;
            }
        }
    }

    CVPixelBufferUnlockBaseAddress(imageBuffer, kCVPixelBufferLock_ReadOnly);
}

static const uint8_t *find_start_code(const uint8_t *p, const uint8_t *end, int *sc_len) {
    if (end - p < 3) return NULL;

    // Both start codes end in 1 and have at least two preceding zeroes.
    const uint8_t *one = p + 2;
    while ((one = memchr(one, 1, (size_t)(end - one))) != NULL) {
        if (one[-2] == 0 && one[-1] == 0) {
            // Prefer the earlier start when the four-byte prefix also fits.
            *sc_len = one - p >= 3 && one[-3] == 0 ? 4 : 3;
            return one + 1 - *sc_len;
        }
        ++one;
    }
    return NULL;
}

VtDecoder *vt_decoder_new(void) {
    return (VtDecoder *)calloc(1, sizeof(VtDecoder));
}

void vt_decoder_free(VtDecoder *dec) {
    if (!dec) return;
    if (dec->session) {
        VTDecompressionSessionWaitForAsynchronousFrames(dec->session);
        VTDecompressionSessionInvalidate(dec->session);
        CFRelease(dec->session);
    }
    if (dec->fmt) CFRelease(dec->fmt);
    free(dec->out_buf);
    free(dec);
}

int vt_decoder_configure(VtDecoder *dec, const uint8_t *annexb, size_t len) {
    if (!dec || !annexb || len == 0) return -1;
    const uint8_t *sps = NULL, *pps = NULL;
    size_t sps_len = 0, pps_len = 0;

    const uint8_t *cur = annexb;
    const uint8_t *end = annexb + len;
    int sc_len = 0;
    const uint8_t *nal = find_start_code(cur, end, &sc_len);

    while (nal != NULL) {
        const uint8_t *nal_start = nal + sc_len;
        int next_sc = 0;
        const uint8_t *next = find_start_code(nal_start, end, &next_sc);
        const uint8_t *nal_end = next ? next : end;
        if (nal_end > nal_start) {
            uint8_t nal_type = nal_start[0] & 0x1F;
            if (nal_type == 7) {
                sps = nal_start;
                sps_len = (size_t)(nal_end - nal_start);
            } else if (nal_type == 8) {
                pps = nal_start;
                pps_len = (size_t)(nal_end - nal_start);
            }
        }
        nal = next;
        sc_len = next_sc;
    }

    if (!sps || !pps) return -1;

    if (dec->session) {
        VTDecompressionSessionWaitForAsynchronousFrames(dec->session);
        VTDecompressionSessionInvalidate(dec->session);
        CFRelease(dec->session);
        dec->session = NULL;
    }
    if (dec->fmt) {
        CFRelease(dec->fmt);
        dec->fmt = NULL;
    }

    const uint8_t *param_sets[2] = { sps, pps };
    size_t param_sizes[2] = { sps_len, pps_len };
    OSStatus st = CMVideoFormatDescriptionCreateFromH264ParameterSets(
        kCFAllocatorDefault, 2, param_sets, param_sizes, 4, &dec->fmt
    );
    if (st != noErr) return (int)st;

    int32_t pix_fmt = kCVPixelFormatType_32BGRA;
    CFNumberRef pix_num = CFNumberCreate(kCFAllocatorDefault, kCFNumberSInt32Type, &pix_fmt);
    CFDictionaryRef empty_dict = CFDictionaryCreate(
        kCFAllocatorDefault, NULL, NULL, 0,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks
    );
    if (!pix_num || !empty_dict) {
        if (empty_dict) CFRelease(empty_dict);
        if (pix_num) CFRelease(pix_num);
        return -1;
    }
    const void *keys[3] = {
        kCVPixelBufferPixelFormatTypeKey,
        kCVPixelBufferIOSurfacePropertiesKey,
        kCVPixelBufferMetalCompatibilityKey
    };
    const void *vals[3] = { pix_num, empty_dict, kCFBooleanTrue };
    CFDictionaryRef attrs = CFDictionaryCreate(
        kCFAllocatorDefault, keys, vals, 3,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks
    );
    CFRelease(empty_dict);
    CFRelease(pix_num);
    if (!attrs) return -1;

    VTDecompressionOutputCallbackRecord cb = { vt_output_callback, dec };
    st = VTDecompressionSessionCreate(
        kCFAllocatorDefault, dec->fmt, NULL, attrs, &cb, &dec->session
    );
    CFRelease(attrs);
    if (st == noErr && dec->session) {
        VTSessionSetProperty(dec->session, kVTDecompressionPropertyKey_RealTime, kCFBooleanTrue);
    }
    return (int)st;
}

int vt_annexb_avcc_size(const uint8_t *annexb, size_t len, size_t *out_avcc_len) {
    if (!out_avcc_len) return -1;
    *out_avcc_len = 0;
    if (!annexb || len == 0) return -3;

    const uint8_t *end = annexb + len;
    int sc_len = 0;
    const uint8_t *nal = find_start_code(annexb, end, &sc_len);
    size_t total = 0;
    while (nal != NULL) {
        const uint8_t *nal_start = nal + sc_len;
        int next_sc = 0;
        const uint8_t *next = find_start_code(nal_start, end, &next_sc);
        const uint8_t *nal_end = next ? next : end;
        size_t nlen = (size_t)(nal_end - nal_start);
        if (nlen > 0) {
            if (nlen > (size_t)UINT32_MAX || total > SIZE_MAX - 4 - nlen) {
                return -4;
            }
            total += 4 + nlen;
        }
        nal = next;
        sc_len = next_sc;
    }
    if (total == 0) return -3;
    *out_avcc_len = total;
    return 0;
}

int vt_annexb_to_avcc(const uint8_t *annexb, size_t len, uint8_t **out_buf, size_t *out_len) {
    if (!out_buf || !out_len) return -1;
    *out_buf = NULL;
    *out_len = 0;

    size_t avcc_cap = 0;
    int sz_rc = vt_annexb_avcc_size(annexb, len, &avcc_cap);
    if (sz_rc != 0) return sz_rc;

    uint8_t *avcc = (uint8_t *)malloc(avcc_cap);
    if (!avcc) return -2;
    size_t avcc_len = 0;

    const uint8_t *end = annexb + len;
    int sc_len = 0;
    const uint8_t *nal = find_start_code(annexb, end, &sc_len);
    while (nal != NULL) {
        const uint8_t *nal_start = nal + sc_len;
        int next_sc = 0;
        const uint8_t *next = find_start_code(nal_start, end, &next_sc);
        const uint8_t *nal_end = next ? next : end;
        size_t nlen = (size_t)(nal_end - nal_start);
        if (nlen > 0) {
            if (avcc_len + 4 + nlen > avcc_cap) {
                free(avcc);
                return -4;
            }
            uint32_t nlen32 = (uint32_t)nlen;
            avcc[avcc_len++] = (uint8_t)((nlen32 >> 24) & 0xFF);
            avcc[avcc_len++] = (uint8_t)((nlen32 >> 16) & 0xFF);
            avcc[avcc_len++] = (uint8_t)((nlen32 >> 8) & 0xFF);
            avcc[avcc_len++] = (uint8_t)(nlen32 & 0xFF);
            memcpy(avcc + avcc_len, nal_start, nlen);
            avcc_len += nlen;
        }
        nal = next;
        sc_len = next_sc;
    }

    *out_buf = avcc;
    *out_len = avcc_len;
    return 0;
}

void vt_avcc_free(uint8_t *buf) {
    free(buf);
}

int vt_decoder_decode(VtDecoder *dec, const uint8_t *annexb, size_t len) {
    if (!dec || !dec->session || !dec->fmt) return -1;

    uint8_t *avcc = NULL;
    size_t avcc_len = 0;
    int conv_rc = vt_annexb_to_avcc(annexb, len, &avcc, &avcc_len);
    if (conv_rc != 0) return conv_rc;

    CMBlockBufferRef block = NULL;
    OSStatus st = CMBlockBufferCreateWithMemoryBlock(
        kCFAllocatorDefault, avcc, avcc_len, kCFAllocatorMalloc,
        NULL, 0, avcc_len, 0, &block
    );
    if (st != noErr) {
        free(avcc);
        return (int)st;
    }

    CMSampleBufferRef sample = NULL;
    const size_t sample_size = avcc_len;
    st = CMSampleBufferCreateReady(
        kCFAllocatorDefault, block, dec->fmt, 1, 0, NULL, 1, &sample_size, &sample
    );
    CFRelease(block);
    if (st != noErr) return (int)st;

    dec->has_frame = 0;
    VTDecodeInfoFlags flags_out = 0;
    st = VTDecompressionSessionDecodeFrame(dec->session, sample, 0, NULL, &flags_out);
    CFRelease(sample);
    if (st != noErr) return (int)st;
    VTDecompressionSessionWaitForAsynchronousFrames(dec->session);
    return dec->has_frame ? 0 : 1;
}

const uint32_t *vt_decoder_frame_ptr(const VtDecoder *dec, int *w, int *h) {
    if (!dec || !dec->has_frame || !w || !h) return NULL;
    *w = dec->width;
    *h = dec->height;
    return dec->out_buf;
}
