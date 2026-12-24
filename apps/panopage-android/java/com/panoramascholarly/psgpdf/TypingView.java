package com.panoramascholarly.psgpdf;

import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

/**
 * What the on-screen keyboard types into: an unseen view that passes everything on to the text
 * field the interface draws. Without it a NativeActivity gets key presses only, and input methods
 * that compose (pinyin, zhuyin, Hangul, kana) can't type at all.
 */
final class TypingView extends View {
    private final MainActivity activity;

    TypingView(MainActivity activity) {
        super(activity);
        this.activity = activity;
    }

    /** A text field has the focus: start afresh, so nothing carries over from another field. */
    void start() {
        setFocusable(true);
        setFocusableInTouchMode(true);
        if (requestFocus()) activity.keyboard().restartInput(this);
    }

    void stop() {
        clearFocus();
        setFocusable(false);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        // No suggestions: the keyboard can't see the text around the cursor, so it would correct
        // words it only half knows.
        info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        info.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_NONE;
        return new Typing();
    }

    private final class Typing extends BaseInputConnection {
        /** What is being composed now, not yet part of the text. */
        private String composing = "";

        Typing() {
            super(TypingView.this, false);
        }

        private void compose(String text) {
            composing = text;
            activity.tell(MainActivity.event("compose", "text", text));
        }

        private void commit(String text) {
            composing = "";
            activity.tell(MainActivity.event("commit", "text", text));
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            compose(text.toString());
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            if ("\n".contentEquals(text)) {
                finishComposingText();
                activity.tell(MainActivity.event("enter"));
            } else {
                commit(text.toString());
            }
            return true;
        }

        @Override
        public boolean finishComposingText() {
            if (!composing.isEmpty()) commit(composing);
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            activity.tell(MainActivity.event("delete_utf16", "before", before, "after", after));
            return true;
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int before, int after) {
            activity.tell(MainActivity.event("delete", "before", before, "after", after));
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            finishComposingText();
            activity.tell(MainActivity.event("enter"));
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent key) {
            if (key.getAction() != KeyEvent.ACTION_DOWN) return true;
            switch (key.getKeyCode()) {
                case KeyEvent.KEYCODE_DEL:
                    activity.tell(MainActivity.event("delete", "before", 1, "after", 0));
                    break;
                case KeyEvent.KEYCODE_FORWARD_DEL:
                    activity.tell(MainActivity.event("delete", "before", 0, "after", 1));
                    break;
                case KeyEvent.KEYCODE_ENTER:
                case KeyEvent.KEYCODE_NUMPAD_ENTER:
                    finishComposingText();
                    activity.tell(MainActivity.event("enter"));
                    break;
                default:
                    int character = key.getUnicodeChar();
                    if (character != 0) commit(new String(Character.toChars(character)));
            }
            return true;
        }
    }
}
