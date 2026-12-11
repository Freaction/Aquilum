package com.dmitriy.aquilum;

import android.text.Editable;
import android.text.method.TextKeyListener;
import android.view.KeyEvent;
import android.view.inputmethod.BaseInputConnection;

final class ImeConnection extends BaseInputConnection {
    private final ImeView view;

    ImeConnection(ImeView view) {
        super(view, true);
        this.view = view;
    }

    @Override
    public Editable getEditable() {
        return view.text;
    }

    @Override
    public boolean beginBatchEdit() {
        view.batch++;
        return true;
    }

    @Override
    public boolean endBatchEdit() {
        view.batch = Math.max(0, view.batch - 1);
        return view.edited(view.batch > 0);
    }

    @Override
    public boolean commitText(CharSequence value, int position) {
        return view.edited(super.commitText(value, position));
    }

    @Override
    public boolean setComposingText(CharSequence value, int position) {
        return view.edited(super.setComposingText(value, position));
    }

    @Override
    public boolean setComposingRegion(int start, int end) {
        return view.edited(super.setComposingRegion(start, end));
    }

    @Override
    public boolean finishComposingText() {
        return view.edited(super.finishComposingText());
    }

    @Override
    public boolean deleteSurroundingText(int before, int after) {
        return view.edited(super.deleteSurroundingText(before, after));
    }

    @Override
    public boolean deleteSurroundingTextInCodePoints(int before, int after) {
        return view.edited(super.deleteSurroundingTextInCodePoints(before, after));
    }

    @Override
    public boolean setSelection(int start, int end) {
        return view.edited(super.setSelection(start, end));
    }

    @Override
    public boolean performContextMenuAction(int id) {
        view.send(false);
        return ImeView.onImeAction(id);
    }

    @Override
    public boolean sendKeyEvent(KeyEvent event) {
        if (view.multiline && event.getKeyCode() == KeyEvent.KEYCODE_ENTER) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                beginBatchEdit();
                finishComposingText();
                commitText("\n", 1);
                endBatchEdit();
            }
            return true;
        }
        if (typed(event)) {
            if (event.getAction() != KeyEvent.ACTION_UP) {
                beginBatchEdit();
                TextKeyListener keys = TextKeyListener.getInstance();
                if (event.getAction() == KeyEvent.ACTION_MULTIPLE) {
                    keys.onKeyOther(view, view.text, event);
                } else {
                    keys.onKeyDown(view, view.text, event.getKeyCode(), event);
                }
                endBatchEdit();
            }
            return true;
        }
        view.send(false);
        return super.sendKeyEvent(event);
    }

    private static boolean typed(KeyEvent event) {
        int code = event.getKeyCode();
        if (event.isCtrlPressed() || event.isMetaPressed()) {
            return false;
        }
        if (code == KeyEvent.KEYCODE_DEL || code == KeyEvent.KEYCODE_FORWARD_DEL) {
            return true;
        }
        if (event.getAction() == KeyEvent.ACTION_MULTIPLE) {
            return code == KeyEvent.KEYCODE_UNKNOWN;
        }
        int c = event.getUnicodeChar();
        return c >= ' ' && c != 0x7f;
    }
}
