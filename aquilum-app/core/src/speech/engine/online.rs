use std::os::raw::c_char;

pub(super) type Str = *const c_char;

#[repr(C)]
pub(super) struct Feature {
    pub(super) sample_rate: i32,
    pub(super) feature_dim: i32,
}

#[repr(C)]
pub(super) struct Transducer {
    pub(super) encoder: Str,
    pub(super) decoder: Str,
    pub(super) joiner: Str,
}

#[repr(C)]
pub(super) struct CtcFst {
    graph: Str,
    max_active: i32,
}

#[repr(C)]
pub(super) struct OnlineModel {
    pub(super) transducer: Transducer,
    paraformer: [Str; 2],
    zipformer2_ctc: Str,
    pub(super) tokens: Str,
    pub(super) num_threads: i32,
    pub(super) provider: Str,
    debug: i32,
    model_type: Str,
    modeling_unit: Str,
    bpe_vocab: Str,
    tokens_buf: Str,
    tokens_buf_size: i32,
    nemo_ctc: Str,
    t_one_ctc: Str,
}

#[repr(C)]
pub(super) struct OnlineConfig {
    pub(super) feat: Feature,
    pub(super) model: OnlineModel,
    pub(super) decoding_method: Str,
    max_active_paths: i32,
    pub(super) enable_endpoint: i32,
    pub(super) rule1_min_trailing_silence: f32,
    pub(super) rule2_min_trailing_silence: f32,
    pub(super) rule3_min_utterance_length: f32,
    hotwords_file: Str,
    hotwords_score: f32,
    ctc_fst: CtcFst,
    rule_fsts: Str,
    rule_fars: Str,
    blank_penalty: f32,
    hotwords_buf: Str,
    hotwords_buf_size: i32,
    homophones: [Str; 3],
}
