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
struct CtcFst {
    graph: Str,
    max_active: i32,
}

#[repr(C)]
struct Whisper {
    paths: [Str; 4],
    numbers: [i32; 3],
}

#[repr(C)]
struct SenseVoice {
    paths: [Str; 2],
    use_itn: i32,
}

#[repr(C)]
struct Canary {
    paths: [Str; 4],
    use_pnc: i32,
}

#[repr(C)]
struct FunAsrNano {
    paths: [Str; 6],
    max_new_tokens: i32,
    temperature: f32,
    top_p: f32,
    seed: i32,
    language: Str,
    itn: i32,
    hotwords: Str,
}

#[repr(C)]
struct Qwen3 {
    paths: [Str; 4],
    max_total_len: i32,
    max_new_tokens: i32,
    temperature: f32,
    top_p: f32,
    seed: i32,
    hotwords: Str,
}

#[repr(C)]
struct Cohere {
    paths: [Str; 3],
    use_punct: i32,
    use_itn: i32,
}

#[repr(C)]
struct Lm {
    model: Str,
    scale: f32,
}

#[repr(C)]
pub(super) struct OfflineModel {
    pub(super) transducer: Transducer,
    paraformer: Str,
    nemo_ctc: Str,
    whisper: Whisper,
    tdnn: Str,
    pub(super) tokens: Str,
    pub(super) num_threads: i32,
    debug: i32,
    pub(super) provider: Str,
    pub(super) model_type: Str,
    pub(super) modeling_unit: Str,
    bpe_vocab: Str,
    telespeech_ctc: Str,
    sense_voice: SenseVoice,
    moonshine: [Str; 5],
    fire_red_asr: [Str; 2],
    dolphin: Str,
    zipformer_ctc: Str,
    canary: Canary,
    wenet_ctc: Str,
    omnilingual: Str,
    medasr: Str,
    funasr_nano: FunAsrNano,
    fire_red_asr_ctc: Str,
    qwen3_asr: Qwen3,
    cohere_transcribe: Cohere,
}

#[repr(C)]
pub(super) struct OfflineConfig {
    pub(super) feat: Feature,
    pub(super) model: OfflineModel,
    lm: Lm,
    pub(super) decoding_method: Str,
    pub(super) max_active_paths: i32,
    hotwords_file: Str,
    hotwords_score: f32,
    rule_fsts: Str,
    rule_fars: Str,
    blank_penalty: f32,
    homophones: [Str; 3],
    ctc_fst: CtcFst,
}
