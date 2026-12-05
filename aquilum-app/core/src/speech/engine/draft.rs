use super::api::{Api, Recognizer, Stream};
use super::online::{Feature, OnlineConfig};
use super::{transcript, Files};
use std::path::Path;
use std::sync::Arc;

const TAIL_SECONDS: f32 = 0.66;
pub(in crate::speech) const LONGEST_PHRASE: f32 = 15.0;

struct Shared {
    api: Arc<Api>,
    recognizer: *const Recognizer,
}

impl Drop for Shared {
    fn drop(&mut self) { unsafe { (self.api.online_destroy)(self.recognizer) }; }
}

pub(in crate::speech) struct Draft {
    shared: Arc<Shared>,
    stream: *const Stream,
    rate: i32,
    text: String,
    /// Начала слов: байт в тексте и отсчёт принятого звука; `last` — отсчёт последнего токена.
    words: Vec<(usize, usize)>,
    last: usize,
    fed: usize,
}

// Streams share one recognizer and are decoded sequentially by the dictation worker.
unsafe impl Send for Draft {}

impl Draft {
    pub(super) fn open(api: Arc<Api>, dir: &Path, rate: i32, english: bool) -> Option<Draft> {
        let files = Files::open(dir, super::draft(english))?;
        let mut config: OnlineConfig = unsafe { std::mem::zeroed() };
        config.feat = Feature { sample_rate: 16_000, feature_dim: 80 };
        config.model.transducer = files.transducer();
        config.model.tokens = files.at(3);
        config.model.num_threads = 1;
        config.model.provider = c"cpu".as_ptr();
        config.decoding_method = c"greedy_search".as_ptr();
        config.enable_endpoint = 1;
        config.rule1_min_trailing_silence = 2.0;
        config.rule2_min_trailing_silence = 1.0;
        config.rule3_min_utterance_length = LONGEST_PHRASE;
        let recognizer = unsafe { (api.online_create)(&config) };
        if recognizer.is_null() {
            return None;
        }
        let stream = unsafe { (api.online_stream)(recognizer) };
        if stream.is_null() {
            unsafe { (api.online_destroy)(recognizer) };
            return None;
        }
        Some(Draft { shared: Arc::new(Shared { api, recognizer }), stream, rate, text: String::new(), words: Vec::new(), last: 0, fed: 0 })
    }

    pub(in crate::speech) fn fork(&self) -> Option<Draft> {
        let stream = unsafe { (self.shared.api.online_stream)(self.shared.recognizer) };
        (!stream.is_null()).then(|| Draft { shared: Arc::clone(&self.shared), stream, rate: self.rate, text: String::new(), words: Vec::new(), last: 0, fed: 0 })
    }

    pub(in crate::speech) fn accept(&mut self, samples: &[f32]) -> bool {
        unsafe { (self.shared.api.online_accept)(self.stream, self.rate, samples.as_ptr(), samples.len() as i32) };
        self.fed += samples.len();
        self.decode()
    }

    pub(in crate::speech) fn text(&self) -> &str {
        &self.text
    }

    /// Сколько звука принято после последнего распознанного токена; `None`, пока слов нет.
    pub(in crate::speech) fn since(&self) -> Option<usize> {
        (!self.words.is_empty()).then(|| self.fed.saturating_sub(self.last))
    }

    /// Текст до и после места в звуке, отстоящего от конца принятого на `age` отсчётов; граница идёт по началу слова.
    pub(in crate::speech) fn split(&self, age: usize) -> (&str, &str) {
        let cut = self.fed.saturating_sub(age);
        let at = self.words.iter().find(|&&(_, place)| place >= cut).map_or(self.text.len(), |&(offset, _)| offset);
        self.text.split_at_checked(at).unwrap_or((&self.text, ""))
    }

    pub(in crate::speech) fn endpoint(&self) -> bool {
        unsafe { (self.shared.api.online_endpoint)(self.shared.recognizer, self.stream) != 0 }
    }

    pub(in crate::speech) fn reset(&mut self) {
        unsafe { (self.shared.api.online_reset)(self.shared.recognizer, self.stream) };
        self.forget();
    }

    pub(in crate::speech) fn finish(&mut self) {
        let silence = vec![0.0; (self.rate as f32 * TAIL_SECONDS) as usize];
        unsafe {
            (self.shared.api.online_accept)(self.stream, self.rate, silence.as_ptr(), silence.len() as i32);
            (self.shared.api.online_finished)(self.stream);
        }
        self.decode();
    }

    pub(in crate::speech) fn restart(&mut self) {
        unsafe {
            (self.shared.api.online_stream_destroy)(self.stream);
            self.stream = (self.shared.api.online_stream)(self.shared.recognizer);
        }
        self.forget();
        self.fed = 0;
    }

    fn forget(&mut self) {
        self.text.clear();
        self.words.clear();
    }

    /// Ответ движка разбирается только после нового шага модели: между шагами он тот же.
    fn decode(&mut self) -> bool {
        let mut stepped = false;
        let heard = unsafe {
            while (self.shared.api.online_ready)(self.shared.recognizer, self.stream) != 0 {
                (self.shared.api.online_decode)(self.shared.recognizer, self.stream);
                stepped = true;
            }
            if !stepped {
                return false;
            }
            transcript((self.shared.api.online_json)(self.shared.recognizer, self.stream), self.shared.api.online_json_free)
        };
        let place = |seconds: f64| ((heard.start_time + seconds) * f64::from(self.rate)) as usize;
        let lead = heard.tokens.first().map_or(0, |token| token.len() - token.trim_start().len());
        self.words.clear();
        let mut offset = 0_usize;
        for (token, &time) in heard.tokens.iter().zip(&heard.timestamps) {
            if offset == 0 || token.starts_with(' ') {
                self.words.push((offset.saturating_sub(lead), place(time)));
            }
            offset += token.len();
            self.last = place(time);
        }
        let changed = heard.text != self.text;
        self.text = heard.text;
        changed
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        unsafe {
            (self.shared.api.online_stream_destroy)(self.stream);
        }
    }
}
