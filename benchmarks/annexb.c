#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "../crates/box-mirror/src/vt_decode.c"

#define CAND static __attribute__((noinline)) const uint8_t *

CAND reference(const uint8_t *p, const uint8_t *end, int *sc_len) {
    while (end - p >= 3) {
        if (p[0] == 0 && p[1] == 0 && p[2] == 1) {
            *sc_len = 3;
            return p;
        }
        if (end - p >= 4 && p[0] == 0 && p[1] == 0 && p[2] == 0 && p[3] == 1) {
            *sc_len = 4;
            return p;
        }
        p++;
    }
    return NULL;
}

typedef const uint8_t *(*scan_fn)(const uint8_t *, const uint8_t *, int *);
static const struct { const char *name; scan_fn scan; } methods[] = {
    {"baseline", reference}, {"current", find_start_code},
};
#define METHODS (sizeof methods / sizeof methods[0])

static void check(const uint8_t *data, size_t size) {
    int expected_len = -3;
    const uint8_t *expected = reference(data, data + size, &expected_len);
    for (size_t j = 0; j < METHODS; ++j) {
        int len = -3;
        assert(methods[j].scan(data, data + size, &len) == expected);
        assert(len == expected_len);
    }
}

static uint32_t next(uint32_t *state) {
    *state = *state * UINT32_C(1664525) + UINT32_C(1013904223);
    return *state >> 24;
}

static void test_candidates(void) {
    uint8_t data[400];
    for (size_t size = 0, combinations = 1; size <= 9; ++size, combinations *= 3) {
        for (size_t index = 0; index < combinations; ++index) {
            size_t word = index;
            for (size_t i = 0; i < size; ++i, word /= 3) data[i] = (uint8_t)(word % 3);
            check(data, size);
        }
    }
    uint32_t state = 2620889;
    for (size_t i = 0; i < 24000; ++i) {
        size_t offset = i % 17;
        size_t size = next(&state);
        for (size_t j = 0; j < size; ++j) data[j + offset] = (uint8_t)(next(&state) & 7);
        check(data + offset, size);
    }
    for (size_t position = 0; position < sizeof data - 4; ++position) {
        for (int length = 3; length <= 4; length++) {
            memset(data, 2, sizeof data);
            memset(&data[position], 0, length - 1);
            data[position + length - 1] = 1;
            check(data, sizeof data);
        }
    }
}

static size_t scan_all(scan_fn run, const uint8_t *p, const uint8_t *end) {
    size_t count = 0;
    int len;
    while ((p = run(p, end, &len)) != NULL) {
        p += len;
        count++;
    }
    return count;
}

static int compare_double(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}

static void measure(const char *name, const uint8_t *data, size_t bytes) {
    double ns[METHODS][15];
    size_t n = 1024 * 1024 / bytes;
    if (n < 4) n = 4;
    volatile size_t use_result = 0;
    for (size_t round = 0; round < 17; ++round) {
        for (size_t offset = 0; offset < METHODS; ++offset) {
            size_t i = (round + (round % 2 ? METHODS - offset : offset)) % METHODS;
            scan_fn run = methods[i].scan;
            uint64_t start = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID);
            size_t count = 0;
            for (size_t j = 0; j < n; ++j) {
                __asm__ volatile("" : : "r"(data) : "memory");
                count += scan_all(run, data, data + bytes);
            }
            uint64_t elapsed = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - start;
            use_result = count;
            if (round >= 2) ns[i][round - 2] = (double)elapsed / n;
        }
    }
    assert(use_result != 0);
    for (size_t i = 0; i < METHODS; ++i) {
        qsort(ns[i], 15, sizeof(double), compare_double);
        printf("find_start_code-%s,%s,%.3f,%.3f,%.3f\n", name, methods[i].name, ns[i][7], ns[i][1], ns[i][13]);
    }
}

int main(int argc, char **argv) {
    test_candidates();
    puts("case,variant,p50_ns,p10_ns,p90_ns");
    uint8_t *data = malloc(4 * 1024 * 1024);
    assert(data);
    uint32_t state = 18383;
    const size_t sizes[] = {128, 4096, 32768, 262144};
    for (size_t i = 0; i < sizeof sizes / sizeof sizes[0]; ++i) {
        const size_t n = sizes[i];
        for (size_t j = 0; j < n; ++j) data[j] = (uint8_t)next(&state);
        for (size_t j = 0; j + 4 < n; j += n / 4) {
            data[j] = 0; data[j + 1] = 0; data[j + 2] = 0; data[j + 3] = 1;
        }
        char name[32];
        snprintf(name, sizeof name, "%zu-bytes", n);
        measure(name, data, n);
    }
    if (argc > 1) {
        FILE *input = fopen(argv[1], "rb");
        assert(input);
        size_t bytes = fread(data, 1, 4 * 1024 * 1024, input);
        assert(bytes > 0 && feof(input));
        fclose(input);
        measure("h264-testsrc", data, bytes);
    }
    free(data);
    return 0;
}
