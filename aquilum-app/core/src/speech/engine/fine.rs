use super::api::{Api, Recognizer};
use super::offline::OfflineConfig;
use super::online::Feature;
use super::{transcript, Files};
use std::path::Path;
use std::collections::HashSet;
use std::ffi::CString;
use std::sync::Arc;

pub(in crate::speech) struct Fine {
    api: Arc<Api>,
    recognizer: *const Recognizer,
    rate: i32,
    vocabulary: HashSet<String>,
    hotwords: Option<CString>,
}

unsafe impl Send for Fine {}

impl Fine {
    pub(super) fn open(api: Arc<Api>, dir: &Path, rate: i32, threads: usize) -> Option<Fine> {
        let files = Files::open(dir, &super::FINAL)?;
        let mut config: OfflineConfig = unsafe { std::mem::zeroed() };
        config.feat = Feature { sample_rate: 16_000, feature_dim: 64 };
        config.model.transducer = files.transducer();
        config.model.tokens = files.at(3);
        config.model.num_threads = threads as i32;
        config.model.provider = c"cpu".as_ptr();
        config.model.model_type = c"nemo_transducer".as_ptr();
        config.model.modeling_unit = c"cjkchar".as_ptr();
        config.decoding_method = c"modified_beam_search".as_ptr();
        config.max_active_paths = 2;
        let recognizer = unsafe { (api.offline_create)(&config) };
        (!recognizer.is_null()).then(|| Fine { api, recognizer, rate, vocabulary: std::fs::read_to_string(dir.join("tokens.txt")).unwrap_or_default().lines().filter_map(|line| line.rsplit_once(' ').map(|(token, _)| token.to_owned())).collect(), hotwords: None })
    }

    pub(in crate::speech) fn set_terms(&mut self, terms: &[String]) {
        let mut encoded = Vec::new();
        for term in terms.iter().take(8) {
            let text = format!("▁{term}");
            let mut rest = text.as_str();
            let mut tokens = Vec::new();
            while !rest.is_empty() {
                let end = std::iter::once(rest.len()).chain(rest.char_indices().map(|(i, _)| i).rev().filter(|&i| i > 0)).find(|&end| self.vocabulary.contains(&rest[..end]));
                let Some(end) = end else { tokens.clear(); break };
                tokens.push(&rest[..end]);
                rest = &rest[end..];
            }
            if !tokens.is_empty() { encoded.push(tokens.join(" ")); }
        }
        let weight = (12.0_f32 / encoded.len().max(1) as f32).min(2.0);
        self.hotwords = CString::new(encoded.iter().map(|term| format!("{term} :{weight:.3}")).collect::<Vec<_>>().join("/")).ok().filter(|value| !value.as_bytes().is_empty());
    }

    pub(in crate::speech) fn transcribe(&self, samples: &[f32]) -> String {
        unsafe {
            let stream = match &self.hotwords { Some(hints) => (self.api.offline_hotwords)(self.recognizer, hints.as_ptr()), None => (self.api.offline_stream)(self.recognizer) };
            if stream.is_null() { return String::new(); }
            (self.api.offline_accept)(stream, self.rate, samples.as_ptr(), samples.len() as i32);
            (self.api.offline_decode)(self.recognizer, stream);
            let text = transcript((self.api.offline_json)(stream), self.api.offline_json_free).text;
            (self.api.offline_stream_destroy)(stream);
            text
        }
    }
}

impl Drop for Fine {
    fn drop(&mut self) {
        unsafe { (self.api.offline_destroy)(self.recognizer) };
    }
}
