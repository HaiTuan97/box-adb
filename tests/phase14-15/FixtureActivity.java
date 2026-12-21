package com.pixel5remote.phase15fixture;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import org.json.JSONObject;

public final class FixtureActivity extends Activity implements View.OnTouchListener, TextWatcher,
        android.widget.PopupMenu.OnDismissListener {
    private EditText editor;
    private TextView details;
    private TextView gesture;
    private long down;
    private long elapsed;
    private int lastX;
    private int lastY;
    private int keyMeta;
    private int keyCode;
    private boolean hold;
    private android.widget.PopupMenu activePopup;
    private String stored;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(24, 24, 24, 24);
        TextView title = new TextView(this);
        title.setText("BOX REMOTE FIXTURE ACTIVE");
        root.addView(title);
        TextView hidden = new TextView(this);
        hidden.setText("BOX REMOTE HIDDEN NODE");
        hidden.setVisibility(View.GONE);
        root.addView(hidden);
        editor = new EditText(this);
        editor.setShowSoftInputOnFocus(false);
        editor.setContentDescription("BOX REMOTE EDITOR");
        editor.setSingleLine(true);
        editor.setText("fixture initial");
        root.addView(editor);
        details = new TextView(this);
        root.addView(details);
        gesture = new TextView(this);
        gesture.setText("BOX REMOTE GESTURE AREA");
        gesture.setGravity(Gravity.CENTER);
        gesture.setBackgroundColor(Color.LTGRAY);
        root.addView(gesture, new LinearLayout.LayoutParams(-1, 0, 1));
        gesture.setOnTouchListener(this);
        editor.addTextChangedListener(this);
        setContentView(root);
        editor.requestFocus();
        updateIntent(getIntent());
    }

    public boolean onTouch(View view, MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_DOWN) {
            down = event.getEventTime();
            hold = false;
        }
        if (event.getAction() == MotionEvent.ACTION_UP) {
            elapsed = event.getEventTime() - down;
            lastX = Math.round(event.getRawX());
            lastY = Math.round(event.getRawY());
            hold = elapsed >= 500;
            record();
            if (hold) {
                activePopup = new android.widget.PopupMenu(this, gesture);
                activePopup.getMenu().add("BOX REMOTE HOLD MENU");
                activePopup.setOnDismissListener(this);
                activePopup.show();
                record();
            }
        }
        return true;
    }

    public void beforeTextChanged(CharSequence text, int start, int count, int after) {}
    public void onTextChanged(CharSequence text, int start, int before, int count) { record(); }
    public void afterTextChanged(Editable text) {}
    public void onDismiss(android.widget.PopupMenu menu) {
        activePopup = null;
        record();
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        updateIntent(intent);
    }

    private void updateIntent(Intent intent) {
        if (activePopup != null) activePopup.dismiss();
        editor.requestFocus();
        android.content.SharedPreferences prefs = getSharedPreferences("fixture", MODE_PRIVATE);
        if (intent.hasExtra("seed")) {
            prefs.edit().putString("stored", intent.getStringExtra("seed")).apply();
        }
        stored = prefs.getString("stored", "");
        details.setText(intent.getDataString() == null ? "fixture default" : intent.getDataString());
        if (intent.hasExtra("initial")) editor.setText(intent.getStringExtra("initial"));
        record();
    }

    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getAction() == KeyEvent.ACTION_DOWN) {
            keyMeta = event.getMetaState();
            keyCode = event.getKeyCode();
            record();
        }
        return super.dispatchKeyEvent(event);
    }

    private void record() {
        if (editor == null) return;
        try {
            Intent intent = getIntent();
            JSONObject json = new JSONObject();
            json.put("text", editor.getText().toString());
            json.put("stored", stored);
            json.put("uri", intent.getDataString());
            json.put("name", intent.getStringExtra("name"));
            json.put("count", intent.getIntExtra("count", -1));
            json.put("enabled", intent.getBooleanExtra("enabled", false));
            json.put("key_meta", keyMeta);
            json.put("key_code", keyCode);
            json.put("gesture_ms", elapsed);
            json.put("last_x", lastX);
            json.put("last_y", lastY);
            json.put("hold", hold);
            json.put("hold_menu_open", activePopup != null);
            json.put("updated", SystemClock.uptimeMillis());
            try (FileOutputStream file = openFileOutput("state.json", MODE_PRIVATE)) {
                file.write(json.toString().getBytes(StandardCharsets.UTF_8));
            }
        } catch (Exception e) {
            android.util.Log.e("BoxRemoteFixture", "could not write fixture state", e);
        }
    }
}
