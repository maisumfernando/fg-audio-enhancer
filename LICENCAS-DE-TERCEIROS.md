# Licenças de terceiros

O código do FG Estúdio de Áudio é aberto, sob a licença Apache 2.0. Ele usa o trabalho das pessoas e empresas abaixo.

**Todos os modelos de inteligência artificial do catálogo permitem uso comercial**, inclusive em vídeos monetizados. A conferência foi feita na página oficial de cada um em dezembro de 2026. O som, o texto e a voz que o programa gera são de quem usa.

## Modelos de inteligência artificial

| Função | Modelo | Autor | Licença | Uso comercial | O que ela pede |
|---|---|---|---|---|---|
| Tirar o ruído | [MossFormer2 SE 48K](https://huggingface.co/alibabasglab/MossFormer2_SE_48K) | Alibaba (ClearerVoice-Studio) | Apache 2.0 | Sim | Manter o aviso de licença |
| Recuperar a voz | [UniPASE](https://huggingface.co/Xiaobin-Rong/unipase) | Xiaobin Rong e outros, Universidade de Nanjing | Apache 2.0 (código MIT) | Sim | Manter o aviso de licença |
| Base do UniPASE | [WavLM](https://github.com/microsoft/unilm/tree/master/wavlm) | Microsoft | MIT | Sim | Manter o aviso de licença |
| Transcrição | [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | NVIDIA | CC BY 4.0 | Sim | Dar crédito ao distribuir o modelo |
| Transcrição (outros idiomas) | [Whisper large v3 turbo](https://huggingface.co/openai/whisper-large-v3-turbo) | OpenAI | MIT | Sim | Manter o aviso de licença |
| Tradução e revisão | [Gemma 4 E4B e 12B](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf) | Google | Apache 2.0 | Sim | Manter o aviso de licença |
| Voz da dublagem | [ZONOS3 Mini](https://huggingface.co/Zyphra/ZONOS3-Mini) | Zyphra | Apache 2.0 (código MIT) | Sim | Manter o aviso de licença |

O que foi mudado neles: os pesos do MossFormer2 e do UniPASE, na conversão para ONNX publicada pelo projeto [OpenVoiceOS](https://huggingface.co/OpenVoiceOS-Model-Exports), foram guardados em 16 bits (`ferramentas/prepara_modelos.py`). O Parakeet está em 8 bits, na conversão do projeto [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx). Os outros são os arquivos dos autores ou do whisper.cpp, sem mudança.

Modelos que a pessoa procura por conta própria na Central de modelos têm a licença escrita ao lado do nome. O programa avisa quando ela proíbe uso comercial e não deixa baixar esses.

A dublagem imita o timbre de uma voz. Use com a sua voz ou com autorização de quem fala.

## Programas que vão junto ou são baixados

São executados em separado, sem modificação no código.

| Programa | Para quê | Licença | Código |
|---|---|---|---|
| FFmpeg, com x264 e x265 (compilação BtbN) | Ler e gravar vídeo e áudio | GPL 3.0 | [FFmpeg](https://github.com/FFmpeg/FFmpeg), [compilação](https://github.com/BtbN/FFmpeg-Builds). A versão exata, o endereço e o SHA-256 estão em `ferramentas/VERSOES.txt`, dentro da pasta do programa |
| ONNX Runtime 1.32.0 | Rodar os modelos de som e a transcrição | MIT | [onnxruntime](https://github.com/microsoft/onnxruntime) |
| llama.cpp b13604 | Rodar o tradutor | MIT | [llama.cpp](https://github.com/ggml-org/llama.cpp) |
| whisper.cpp 1.9.6 | Rodar o Whisper | MIT | [whisper.cpp](https://github.com/ggml-org/whisper.cpp) |
| Servidor do ZONOS3 (revisão 77a3baf) | Rodar a voz da dublagem | MIT | [ZONOS3-Mini](https://github.com/Zyphra/ZONOS3-Mini) |
| Bibliotecas do Visual C++ | Base dos programas acima | Redistribuíveis da Microsoft | |

## Interface

[Tauri](https://github.com/tauri-apps/tauri) (MIT ou Apache 2.0), [Svelte](https://github.com/sveltejs/svelte) (MIT), [Vite](https://github.com/vitejs/vite) (MIT) e as fontes [Red Hat Display e Red Hat Text](https://github.com/RedHatOfficial/RedHatFont) (SIL Open Font License 1.1).

## Bibliotecas Rust

* **MIT OR Apache-2.0**: anyhow 1.0.105, base64 0.23.1, bitflags 1.3.2, bitflags 2.13.2, block-buffer 0.10.4, block-buffer 0.12.3, bumpalo 3.20.4, camino 1.2.6, cargo-platform 0.3.3, cc 1.15.0, cfg-if 1.0.5, cmake 0.1.58, cookie 0.18.4, cpufeatures 0.2.17, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.1.7, crypto-common 0.2.2, dasp_frame 0.11.0, dasp_sample 0.11.0, deranged 0.5.9, digest 0.10.7, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, dtoa 1.0.11, dyn-clone 1.0.20, either 1.19.0, erased-serde 0.4.12, fdeflate 0.3.7, find-msvc-tools 0.1.18, flate2 1.1.11, form_urlencoded 1.2.3, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.4, glob 0.3.4, half 2.7.1, hashbrown 0.12.3, hashbrown 0.17.2, heck 0.5.0, html5ever 0.40.1, http 1.6.0, httparse 1.10.1, hybrid-array 0.4.16, ident_case 1.0.1, idna 1.1.0, itoa 1.0.19, jobserver 0.1.36, json-patch 5.0.0, jsonptr 0.8.2, keyboard-types 0.8.3, libc 0.2.192, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, matrixmultiply 0.3.11, memmap2 0.9.12, mime 0.3.18, ndarray 0.17.2, num-complex 0.4.6, num-conv 0.2.2, num-integer 0.1.47, num-traits 0.2.19, once_cell 1.21.4, ort 2.0.0-rc.15, ort-sys 2.0.0-rc.15, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, png 0.18.1, powerfmt 0.2.1, primal-check 0.3.4, proc-macro2 1.0.107, quote 1.0.47, rawpointer 0.2.1, rayon 1.12.0, rayon-core 1.13.0, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, rustc_version 0.4.1, rustfft 6.4.1, rustls-pki-types 1.16.0, scopeguard 1.2.0, semver 1.0.28, serde 1.0.230, serde-untagged 0.1.9, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.29.1, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 1.1.3, serde_with 3.25.0, serde_with_macros 3.25.0, serialize-to-javascript 0.1.2, serialize-to-javascript-impl 0.1.2, servo_arc 0.5.0, sha2 0.10.9, sha2 0.11.3, shlex 2.0.1, siphasher 1.0.5, smallvec 1.16.7, socket2 0.6.7, stable_deref_trait 1.2.1, strength_reduce 0.2.4, string_cache 0.11.0, string_cache_codegen 0.11.2, syn 2.0.119, syn 3.0.10, tendril 0.5.1, thiserror 2.0.21, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, transpose 0.2.3, tray-icon 0.27.0, typeid 1.0.3, typenum 1.20.1, unicode-segmentation 1.14.0, ureq 3.6.0, ureq-proto 0.7.2, url 2.5.9, utf8-zero 0.8.1, version_check 0.9.5, web-time 1.1.0, web_atoms 0.3.0, windows 0.62.2, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.101.0, windows-link 0.2.1, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.101.0, windows-sys 0.52.0, windows-sys 0.61.2, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7, windows_x86_64_msvc 0.52.6.
* **MIT**: bytes 1.12.2, cargo_metadata 0.23.1, cfb 0.14.0, darling 0.24.1, darling_core 0.24.1, darling_macro 0.24.1, derive_more 2.1.1, derive_more-impl 2.1.1, dom_query 0.30.1, ebur128 0.1.11, embed-resource 3.0.12, generic-array 0.14.7, http-range 0.1.7, ico 0.6.0, infer 0.22.0, mio 1.2.6, new_debug_unreachable 1.0.6, open 5.4.5, phf 0.14.0, phf_codegen 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, plist 1.11.0, precomputed-hash 0.1.1, quick-xml 0.42.0, realfft 3.5.1, rfd 0.18.0, schemars 0.8.22, schemars_derive 0.8.22, simd-adler32 0.3.10, strsim 0.11.1, synstructure 0.14.0, tauri-winres 0.3.7, tokio 1.55.0, tracing 0.1.45, tracing-attributes 0.1.32, tracing-core 0.1.37, urlpattern 0.6.0, vswhom 0.1.0, vswhom-sys 0.1.3, webview2-com 0.39.1, webview2-com-macros 0.8.1, webview2-com-sys 0.39.1, winnow 1.0.5, winreg 0.56.0, zip 2.4.2, zmij 1.0.23.
* **Apache-2.0 OR MIT**: autocfg 1.5.2, bit-set 0.11.1, bit-vec 0.10.2, cargo_toml 1.0.1, const-oid 0.10.3, ctor 1.0.15, equivalent 1.0.3, fastrand 2.5.0, fnv 1.0.7, idna_adapter 1.2.2, indexmap 1.9.3, indexmap 2.15.0, muda 0.22.3, pin-project-lite 0.2.19, rustc-hash 2.1.5, tauri 2.13.1, tauri-build 2.8.1, tauri-codegen 2.8.1, tauri-macros 2.8.1, tauri-plugin 2.8.1, tauri-plugin-dialog 2.9.0, tauri-plugin-fs 2.8.0, tauri-plugin-opener 2.7.3, tauri-plugin-single-instance 2.5.5, tauri-runtime 2.13.1, tauri-runtime-wry 2.14.0, tauri-utils 2.11.1, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.29.3, window-vibrancy 0.8.1, wry 0.58.2, zeroize 1.9.2.
* **Unicode-3.0**: icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7.
* **Unlicense OR MIT**: aho-corasick 1.1.5, byteorder 1.5.1, memchr 2.8.4, same-file 1.0.6, walkdir 2.5.1, winapi-util 0.1.11.
* **MPL-2.0**: cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0.
* **BSD-3-Clause**: alloc-no-stdlib 3.0.0, alloc-stdlib 0.3.0, subtle 2.6.1.
* **Apache-2.0**: cpal 0.18.2, tao 0.38.0, zopfli 0.8.4.
* **ISC**: libloading 0.9.1, rustls-webpki 0.103.17, untrusted 0.9.0.
* **Zlib**: foldhash 0.2.0, zlib-rs 0.6.10.
* **MIT OR Zlib OR Apache-2.0**: miniz_oxide 0.8.9, miniz_oxide 0.9.1.
* **MIT OR Apache-2.0 OR Zlib**: raw-window-handle 0.6.2, static_vcruntime 3.0.0.
* **BSD-2-Clause OR Apache-2.0 OR MIT**: zerocopy 0.8.66, zerocopy-derive 0.8.66.
* **0BSD OR MIT OR Apache-2.0**: adler2 2.0.1.
* **ISC AND (Apache-2.0 OR ISC)**: aws-lc-rs 1.20.0.
* **ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)**: aws-lc-sys 0.48.0.
* **BSD-3-Clause AND MIT**: brotli 9.1.6.
* **BSD-3-Clause OR MIT**: brotli-decompressor 6.4.2.
* **Apache-2.0 AND MIT**: dpi 0.1.2.
* **CC0-1.0 OR MIT-0 OR Apache-2.0**: dunce 1.0.5.
* **Apache-2.0 AND ISC**: ring 0.17.14.
* **Apache-2.0 OR ISC OR MIT**: rustls 0.23.49.
* **(MIT OR Apache-2.0) AND Unicode-3.0**: unicode-ident 1.0.27.
* **CDLA-Permissive-2.0**: webpki-roots 1.0.12.

As bibliotecas sob MPL 2.0 são usadas sem modificação, e o código delas está em [crates.io](https://crates.io).
