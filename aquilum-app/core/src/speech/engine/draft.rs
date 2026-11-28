use super::api::{Api, Recognizer, Stream};
use super::online::{Feature, OnlineConfig};
use super::{text, Files};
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
        Some(Draft { shared: Arc::new(Shared { api, recognizer }), stream, rate, text: String::new() })
    }

    pub(in crate::speech) fn fork(&self) -> Option<Draft> {
        let stream = unsafe { (self.shared.api.online_stream)(self.shared.recognizer) };
        (!stream.is_null()).then(|| Draft { shared: Arc::clone(&self.shared), stream, rate: self.rate, text: String::new() })
    }

    pub(in crate::speech) fn accept(&mut self, samples: &[f32]) -> bool {
        unsafe { (self.shared.api.online_accept)(self.stream, self.rate, samples.as_ptr(), samples.len() as i32) };
        self.decode()
    }

    pub(in crate::speech) fn text(&self) -> &str {
        &self.text
    }

    pub(in crate::speech) fn endpoint(&self) -> bool {
        unsafe { (self.shared.api.online_endpoint)(self.shared.recognizer, self.stream) != 0 }
    }

    pub(in crate::speech) fn reset(&mut self) {
        unsafe { (self.shared.api.online_reset)(self.shared.recognizer, self.stream) };
        self.text.clear();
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
        self.text.clear();
    }

    fn decode(&mut self) -> bool {
        let text = unsafe {
            while (self.shared.api.online_ready)(self.shared.recognizer, self.stream) != 0 {
                (self.shared.api.online_decode)(self.shared.recognizer, self.stream);
            }
            text((self.shared.api.online_json)(self.shared.recognizer, self.stream), self.shared.api.online_json_free)
        };
        let changed = text != self.text;
        self.text = text;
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
