package com.dmitriy.aquilum;

import android.content.Context;
import android.content.res.Resources;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.view.inputmethod.InputMethodSubtype;
import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SpellCheckerSession;
import android.view.textservice.SuggestionsInfo;
import android.view.textservice.TextInfo;
import android.view.textservice.TextServicesManager;

import androidx.core.os.ConfigurationCompat;
import androidx.core.os.LocaleListCompat;

import java.util.LinkedHashSet;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

final class Spelling implements SpellCheckerSession.SpellCheckerSessionListener {
    private static final int SHOWN = 5;
    private static final int PATIENCE_SECONDS = 10;
    private static final int ATTEMPTS = 5;
    private static final int WARMING_MILLIS = 250;
    private final Context context;
    private final Handler handler;
    private final Map<String, SpellCheckerSession> sessions = new ConcurrentHashMap<>();
    private final Set<String> asleep = ConcurrentHashMap.newKeySet();
    private volatile int attempts;
    private boolean keyboard;
    private final BlockingQueue<SentenceSuggestionsInfo[]> replies = new LinkedBlockingQueue<>();

    Spelling(Context context) {
        this.context = context;
        HandlerThread thread = new HandlerThread("spelling");
        thread.start();
        handler = new Handler(thread.getLooper());
    }

    private Set<Locale> locales() {
        Set<Locale> locales = new LinkedHashSet<>();
        LocaleListCompat system = ConfigurationCompat.getLocales(Resources.getSystem().getConfiguration());
        for (int i = 0; i < system.size(); i++) locales.add(system.get(i));
        InputMethodManager keyboards = context.getSystemService(InputMethodManager.class);
        for (InputMethodInfo keyboard : keyboards.getEnabledInputMethodList()) {
            for (InputMethodSubtype layout : keyboards.getEnabledInputMethodSubtypeList(keyboard, true)) {
                if (layout.getMode().equals("keyboard")) locales.add(Locale.forLanguageTag(layout.getLocale().replace('_', '-')));
            }
        }
        return locales;
    }

    private <T> T ask(Callable<T> question) throws ExecutionException, InterruptedException {
        FutureTask<T> answer = new FutureTask<>(question);
        handler.post(answer);
        return answer.get();
    }

    private SpellCheckerSession start(Locale locale) {
        TextServicesManager services = context.getSystemService(TextServicesManager.class);
        boolean off = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !services.isSpellCheckerEnabled();
        return off || locale.getLanguage().isEmpty() ? null : services.newSpellCheckerSession(null, locale, this, false);
    }

    String languages() throws ExecutionException, InterruptedException {
        return ask(() -> {
            Set<String> found = new LinkedHashSet<>();
            for (Locale locale : locales()) {
                SpellCheckerSession session = sessions.containsKey(locale.toLanguageTag()) ? null : start(locale);
                if (session != null) session.close();
                if (session != null || sessions.containsKey(locale.toLanguageTag())) found.add(locale.toLanguageTag());
            }
            return String.join("\n", found);
        });
    }

    String open(String language) throws ExecutionException, InterruptedException {
        SpellCheckerSession session = ask(() -> start(Locale.forLanguageTag(language)));
        if (session == null) return null;
        sessions.put(language, session);
        return language;
    }

    void close(String language) {
        asleep.remove(language);
        SpellCheckerSession session = sessions.remove(language);
        if (session != null) session.close();
    }

    private static native void onReady();

    void keyboard(boolean shown) {
        if (shown && !keyboard) {
            attempts = 0;
            retry();
        }
        keyboard = shown;
    }

    private void retry() {
        if (asleep.isEmpty()) return;
        asleep.clear();
        onReady();
    }

    void later(String language) {
        if (asleep.isEmpty() && attempts < ATTEMPTS) handler.postDelayed(this::retry, WARMING_MILLIS << attempts++);
        asleep.add(language);
    }

    String check(String language, String[] words) throws InterruptedException {
        SpellCheckerSession session = sessions.get(language);
        if (session == null || asleep.contains(language)) return null;
        TextInfo[] texts = new TextInfo[words.length];
        for (int i = 0; i < words.length; i++) texts[i] = new TextInfo(words[i]);
        replies.clear();
        session.getSentenceSuggestions(texts, SHOWN);
        SentenceSuggestionsInfo[] reply = replies.poll(PATIENCE_SECONDS, TimeUnit.SECONDS);
        if (reply == null || reply.length < texts.length) {
            close(language);
            return null;
        }
        String[] answers = new String[words.length];
        for (int i = 0; i < words.length; i++) answers[i] = fixes(words[i], reply[i]);
        return String.join("\n", answers);
    }

    private static String fixes(String word, SentenceSuggestionsInfo sentence) {
        if (sentence == null) return "";
        for (int i = 0; i < sentence.getSuggestionsCount(); i++) {
            SuggestionsInfo found = sentence.getSuggestionsInfoAt(i);
            int about = found == null ? 0 : found.getSuggestionsAttributes();
            if ((about & SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO) == 0 || (about & SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY) != 0) continue;
            String before = word.substring(0, sentence.getOffsetAt(i)), after = word.substring(sentence.getOffsetAt(i) + sentence.getLengthAt(i));
            StringBuilder fixes = new StringBuilder("\t");
            for (int j = 0; j < found.getSuggestionsCount(); j++) fixes.append(before).append(found.getSuggestionAt(j).replace("\u200B", "")).append(after).append('\t');
            return fixes.toString();
        }
        return "";
    }

    @Override
    public void onGetSuggestions(SuggestionsInfo[] results) {
    }

    @Override
    public void onGetSentenceSuggestions(SentenceSuggestionsInfo[] results) {
        replies.add(results == null ? new SentenceSuggestionsInfo[0] : results);
    }
}
