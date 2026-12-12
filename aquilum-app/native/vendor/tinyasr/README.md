# tinyasr

**Tiny** **A**utomatic **S**peech **R**ecognition library for running new trained Zipformer2 and Zapformer models, aimed to bring accurate on device speech recognition with small to download models.

Demo at: https://dkaraush.github.io/tinyasr/web/

- Small multilingual [models](#models), benchmarked on FLEURS and Common Voice.
- Punctuation, capitalization and word timestamps.
- Divides long text (>300 characters) into paragraphs using small 700KB `tinypar` model.
- RNN-T and TDT transducers, stateless or LSTM-hybrid decoders; greedy or beam search (width 4 by default).
- Live streaming with re-decodes of the open sentence, or a full-context pass over a finished recording.
- Built-in Silero VAD and end-of-turn head.
- SIMD on ARM (`i8mm`, `dotprod`, plain NEON), x86_64 (AVX-512 VNNI, AVX-VNNI, AVX2 or AVX), and WASM (SIMD128; relaxed SIMD); int4 weights stay int4 in memory (~46 MB loaded for a 38 MB model).
- Multi-threading supported.
- Zero dependencies.

### Models

WER %, second pass (beam 4) / streaming (greedy)

| Model | Size (gzip) | Language | FLEURS | Common Voice |
|---|---|---|---|---|
| `en-ru-uk` (63M) | 31.9 MiB | English | 7.62 / 10.46 | 13.53 / 17.54 |
|  |  | Russian | 5.47 / 7.22 | 4.89 / 7.04 |
|  |  | Ukrainian | 6.13 / 8.22 | 7.78 / 10.29 |
| `en-es-it-pt` (62M) | 30.7 MiB | Spanish | 5.15 / 6.53 | 7.82 / 10.26 |
|  |  | Italian | 4.90 / 6.33 | 8.64 / 10.97 |
|  |  | Portuguese | 6.63 / 8.15 | 6.63 / 8.48 |
| [`uz`](#uzbek-kotib) (64M) | 32.6 MiB | Uzbek (Latin) | 10.06 / 12.95 | 7.05 / 9.32 |
|  |  | Uzbek (Mixed) | 9.69 / 12.67 | 6.81 / 9.24 |
|  |  | Uzbek (Cyrillic) | 9.95 / 12.86 | 6.93 / 9.36 |
| `en-fa` (60M) | 28.7 MiB | Persian | 5.87 / 7.23 | 14.29 / 15.98 |
| `en-km` (60M) | 28.7 MiB | Khmer (CER) | 8.21 / 9.95 | — |
| `ar` (62M) | 29.8 MiB | Arabic | 4.73 / 5.21 | 5.95 / 6.53 |
| `id-ms` (62M) | 29.9 MiB | Indonesian | 5.59 / 7.54 | 5.61 / 10.19 |
|  |  | Malay | 7.98 / 10.01 | — |
| `fr-de` (62M) | 30.8 MiB | French | 8.35 / 9.82 | 13.63 / 15.21 |
|  |  | German | 6.88 / 7.96 | 9.30 / 10.20 |
| `zh` (67M) | 35.5 MiB | Chinese (Simplified) (CER) | 9.16 | 12.57 |
|  |  | Chinese (Traditional) (CER) | 9.04 | — |
| `tr-az` (62M) | 29.9 MiB | Turkish | 7.72 / 9.12 | 9.19 / 11.03 |
|  |  | Azerbaijani | 10.47 / 12.15 | 8.97 / 10.33 |
| `hi-mr-ur` (62M) | 30.4 MiB | Hindi | 10.70 / 12.51 | 11.62 / 17.36 |
|  |  | Marathi | 19.09 / 20.22 | 17.97 / 19.36 |
|  |  | Urdu | 13.72 / 15.07 | 13.14 / 17.27 |
| `pl-cs-sk` (62M) | 30.3 MiB | Polish | 7.08 / 8.13 | 5.53 / 6.36 |
|  |  | Czech | 8.06 / 9.05 | 5.44 / 6.37 |
|  |  | Slovak | 5.21 / 5.80 | 8.06 / 9.17 |
| `bg-sr-hr-bs-sl-mk` (66M) | 35.1 MiB | Bulgarian | 9.13 / 12.46 | 10.68 / 14.33 |
|  |  | Serbian (Cyrillic) | 6.58 / 10.56 | 6.13 / 9.85 |
|  |  | Serbian (Latin) | 6.39 / 11.36 | — |
|  |  | Croatian | 8.40 / 12.42 | — |
|  |  | Bosnian | 8.99 / 13.11 | — |
|  |  | Slovenian | 11.17 / 16.39 | 9.41 / 14.36 |
|  |  | Macedonian | 6.08 / 7.95 | 6.12 / 9.21 |
| `ko` (66M) | 36.0 MiB | Korean (CER) | 5.63 / 6.82 | 5.49 / 7.43 |
| `vi` (66M) | 35.1 MiB | Vietnamese | 6.93 / 9.82 | 5.54 / 10.24 |
| `nl-sv-no-da-is-af` (70M) | 36.5 MiB | Dutch | 11.40 / 19.45 | 7.27 / 20.18 |
|  |  | Swedish | 14.33 / 24.03 | 11.64 / 24.07 |
|  |  | Norwegian (Bokmål) | 8.94 / 14.69 | 19.74 / 42.70 |
|  |  | Norwegian (Nynorsk) | — | 27.23 / 48.17 |
|  |  | Danish | 17.17 / 27.66 | 18.01 / 30.50 |
|  |  | Icelandic | 10.07 / 21.59 | – |
|  |  | Afrikaans | 18.81 / 30.79 | – |
| `ja` (70M) | 37.0 MiB | Japanese (Standard) (CER) | 7.35 / 13.91 | 21.82 / 25.45 |
|  |  | Japanese (Hiragana) (CER) | 5.37 / 11.62 | 16.41 / 18.66 |
|  |  | Japanese (Katakana) (CER) | 5.40 / 11.59 | 16.34 / 18.87 |
| `he` (69M) | 36.1 MiB | Hebrew | 21.36 / 26.57 | 9.91 / 13.03 |
| `kk-ky` (70M) | 36.0 MiB | Kazakh | 8.31 / 12.56 | 13.30 / 21.45 |
|  |  | Kyrgyz | 10.94 / 14.37 | 12.99 / 19.36 |
| `th-lo` (67M) | 35.1 MiB | Thai (CER) | 6.21 / 7.53 | 2.60 / 3.56 |
|  |  | Lao (CER) | 13.10 / 15.23 | 4.15 / 6.68 |
| `my` (66M) | 34.2 MiB | Burmese (CER) | 6.51 / 9.52 | – |
| `gu-bn-pa-si-or-as` (70M) | 36.5 MiB | Gujarati | 17.46 / 22.08 | — |
|  |  | Bengali | 16.20 / 20.41 | 13.66 / 17.35 |
|  |  | Punjabi | 17.04 / 22.09 | 17.45 / 20.87 |
|  |  | Sinhala | — | — |
|  |  | Odia | 19.96 / 23.83 | 26.41 / 28.69 |
|  |  | Assamese | 20.91 / 25.72 | 17.85 / 22.77 |
| `ta-te-kn-ml` (70M) | 37.0 MiB | Tamil | 27.37 / 31.68 | 29.87 / 33.31 |
|  |  | Telugu | 21.48 / 24.39 | 44.38 / 48.77 |
|  |  | Kannada | 18.02 / 21.44 | — |
|  |  | Malayalam | 17.45 / 20.20 | — |
| `hu-fi-et` (69M) | 36.2 MiB | Hungarian | 13.67 / 23.28 | 11.11 / 15.32 |
|  |  | Finnish | 8.73 / 14.17 | 8.68 / 15.69 |
|  |  | Estonian | 10.42 / 15.43 | 14.92 / 22.16 |
| `ro-sq` (67M) | 35.1 MiB | Romanian | 10.84 / 15.27 | 4.14 / 6.94 |
|  |  | Albanian | — | 12.11 / 15.58 |
| `el` (66M) | 34.2 MiB | Greek | 10.27 / 15.70 | 10.04 / 15.02 |

### License

tinyasr, including the model files in `models/`, is licensed under the [GNU General Public License v3.0 or later](LICENSE). If you distribute the app with this library or models, either for non-commercial or commercial use, please contribute to open source and release source code of your app.

Models were trained primarily on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), a corpus of Creative Commons-licensed YouTube audio; see the dataset card for per-source attribution. Voice activity detection uses [Silero VAD](https://github.com/snakers4/silero-vad) (MIT).

### Attribution

<a id="uzbek-kotib"></a>
- The Uzbek model was trained in collaboration with [kotib.ai](https://kotib.ai/), which contributed to dataset collection and benchmarking.
