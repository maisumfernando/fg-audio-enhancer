<p align="center"><img src="docs/assets/marca.svg" width="86" alt=""></p>
<h1 align="center">FG Estúdio de Áudio</h1>
<p align="center">Tira o ruído, recupera a voz, corta pausas e erros e dubla vídeos com a sua voz.<br>Gratuito, de código aberto e inteiro no seu computador.</p>
<p align="center"><a href="https://maisumfernando.github.io/fg-audio-enhancer/"><b>Site</b></a> · <a href="https://github.com/maisumfernando/fg-audio-enhancer/releases/latest"><b>Baixar para Windows</b></a></p>

![Tela do som](docs/assets/telas/som.webp)

## O que ele tem

**Som.** Solte um vídeo ou áudio e o tratamento começa sozinho: saem ventilador, ar-condicionado, trânsito, chiado e eco da sala, e a voz ganha corpo. Quem quiser ajusta graves, brilho, compressão, sibilância, respirações e volume final. Os sons do ambiente ficam separados do ruído, e cada bipe ou clique encontrado pode ser mantido com um clique.

**Cortes.** A fala vira texto, com o tempo de cada palavra. Silêncios, respirações, hesitações, muletas, repetições e frases recomeçadas aparecem marcados, e você decide o que sai. Dá para cortar selecionando palavras ou arrastando na onda.

**Imagem sem perda.** Os quadros são copiados do arquivo original, sem recompressão. Há dois modos de corte: a cópia idêntica, que corta no quadro-chave mais próximo, e o corte exato, que refaz só os quadros em volta de cada corte. Exporte o arquivo inteiro, um trecho ou várias partes.

**Dublagem.** Marque vários idiomas de uma vez. O programa traduz, fala com o timbre da sua voz e encaixa cada frase no tempo do vídeo. Sai como áudio, como um vídeo por idioma ou como um vídeo só com todas as faixas. Cada frase pode ser ouvida, corrigida e gerada de novo.

**Modelos.** A Central de modelos baixa, atualiza e troca os modelos de inteligência artificial, e procura novos no Hugging Face. Todos os do catálogo permitem uso comercial. A licença aparece ao lado do nome.

**Formatos.** Lê MP4, MOV, MKV, WebM, AVI, MP3, WAV, FLAC, M4A, OGG e mais de trinta outros. Grava MP3 de até 320 kbps, WAV de 16, 24 ou 32 bits, FLAC, M4A, OGG e Opus.

**Idiomas da interface.** Português, inglês, espanhol, francês, alemão, italiano, híndi, chinês, japonês, coreano, indonésio, malaio, russo, turco, vietnamita e árabe.

## Instalar

1. Baixe o instalador na [página de versões](https://github.com/maisumfernando/fg-audio-enhancer/releases/latest).
2. Abra o arquivo. O programa não tem assinatura digital paga, e por isso o Windows pode mostrar "O Windows protegeu o computador". Confira o SHA-256 da página de versões, clique em "Mais informações" e em "Executar assim mesmo".
3. Solte um vídeo. Os modelos de som são baixados na primeira vez, e os outros, só quando você usa.

Precisa do Windows 10 ou 11 de 64 bits. São 8 GB de memória para o som e 16 GB para dublar.

## O que sai do seu computador

Nada do que você abre. O programa usa a internet para três coisas: baixar os modelos, ler o catálogo quando você pede atualizações e pesquisar no Hugging Face quando você procura um modelo. Não há conta, anúncio nem coleta de dados.

## Medições

O tratamento foi escolhido numa comparação com 54 gravações: vozes em português e inglês com ventilador, ar-condicionado, trânsito, motocicleta, teclado e salas com eco. O código da comparação está no ramo [`bancada`](https://github.com/maisumfernando/fg-audio-enhancer/tree/bancada).

| | Fidelidade (PESQ, até 4,5) | Naturalidade (DistillMOS, até 5) | Semelhança com a voz original (até 1) |
|---|---|---|---|
| Gravação sem tratamento | 1,60 | 2,83 | 0,78 |
| DeepFilterNet 3 | 2,14 | 3,71 | 0,86 |
| MossFormer2 | 2,31 | 3,76 | 0,85 |
| UniPASE | 2,40 | 4,41 | 0,95 |
| **FG Voz 1, usado aqui** | **2,48** | **4,40** | **0,93** |

São notas calculadas por programas, e não opinião de ouvintes. Serviços pagos, como o Adobe Podcast, não entraram na comparação.

## Limites

* Não separa duas pessoas falando ao mesmo tempo.
* Em gravação muito ruim, a voz recuperada pode trocar uma sílaba. O programa avisa quando a gravação é desse tipo, e a opção "Só limpa" usa a sua voz sem refazer nada.
* A dublagem não mexe nos lábios. A tradução é automática e precisa de conferência.
* Ainda não há dublagem em cantonês: o modelo de voz usado não fala esse idioma.

## Como é feito

O motor é escrito em Rust (`motor/`), e a janela usa Tauri e Svelte (`app/` e `ui/`). O FFmpeg lê e grava os arquivos. Os modelos de som rodam no ONNX Runtime, o tradutor no llama.cpp e a voz no servidor do ZONOS3. O instalador é montado e testado num Windows do GitHub a cada mudança (`.github/workflows/programa.yml`): o teste abre o programa instalado, clica nos botões e confere os arquivos que saem.

## Apoio

O projeto é gratuito. Quem quiser pode apoiar o canal [Fernando Godinho](https://www.youtube.com/results?search_query=Fernando+Godinho) com um Pix para `fjgs@outlook.com`.

## Colaboradores

Este projeto não aceita colaboradores externos. Só Fernando Godinho e o Claude, inclusive no Claude Duet, trabalham neste código.

## Licença

[Apache 2.0](LICENSE). As peças de outras pessoas estão em [Licenças de terceiros](LICENCAS-DE-TERCEIROS.md).
