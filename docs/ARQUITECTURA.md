# Arquitectura

AstroFilm es un *workspace* de Cargo con siete crates. Cada capa solo conoce a
las de debajo, así que el núcleo se prueba sin interfaz, sin FFmpeg y sin red.

```
                 ┌──────────────────────┐    ┌──────────────────────┐
                 │  astrofilm (app)     │    │  astrofilm-cli       │
                 │  egui · cpal · rfd   │    │  clap · MCP por stdio│
                 └──────────┬───────────┘    └──────────┬───────────┘
                            │                           │
                 ┌──────────▼───────────────────────────▼───────────┐
                 │  astrofilm-ai                                    │
                 │  herramientas · copiloto local · Claude (SDK)    │
                 │  Ollama/OpenAI-compatible · Whisper · MCP        │
                 └──────────┬───────────────────────────────────────┘
                            │
                 ┌──────────▼───────────┐
                 │  astrofilm-media     │  FFmpeg como proceso: sondeo, flujos de
                 │                      │  fotogramas, cachés, proxies, exportación
                 └───┬──────────────┬───┘
                     │              │
        ┌────────────▼───┐   ┌──────▼──────────────┐
        │ astrofilm-     │   │ astrofilm-analysis  │  silencios, pulsos (FFT),
        │ render         │   │                     │  EBU R128, escenas, interés,
        │ compositor CPU │   │                     │  igualar color, ondas
        └────────┬───────┘   └─────────────────────┘
                 │
        ┌────────▼───────────┐
        │ astrofilm-core     │  modelo, edición no destructiva, historial,
        │                    │  fotogramas clave, looks, subtítulos
        └────────────────────┘
```

## astrofilm-core

- **Modelo** (`model.rs`): `Project` → `MediaAsset`, `Track`, `Clip`,
  `Effect`, `Transition`, `Marker`, `Snapshot`, `FormatVariant`. Se guarda en
  JSON (`.astrofilm`).
- **Parámetros animables** (`param.rs`): cualquier número con fotogramas clave
  y curvas (lineal, suaves, muelle…).
- **Edición** (`edit.rs`): insertar/sobrescribir, cortar, recortar con
  límites de fuente, *slip*, borrar con rizo, borrar tramos en varias pistas,
  mover entre pistas, velocidad, duplicar, imán. Ninguna operación deja
  solapes dentro de una pista (hay pruebas que lo comprueban).
- **Historial** (`history.rs`): instantáneas del proyecto. Una petición a la
  IA = una entrada.

## astrofilm-render

Compositor en Rust puro con `rayon` y alfa premultiplicado: transformaciones
con rotación y recorte, siete modos de fusión, corrección de color completa,
LUT 3D `.cube` (trilineal), croma, desenfoque separable, enfoque, viñeta,
pixelado, aberración, grano, espejo; nueve transiciones (con **Eclipse**, la
de la marca) y títulos con Outfit, degradados, contorno, sombra y animaciones
(máquina de escribir, *pop*, karaoke). El mezclador de audio aplica volumen
animado, fundidos, velocidad, inverso, pistas silenciadas y limitador.

## astrofilm-media

FFmpeg se usa **como proceso externo**: no hay que enlazar bibliotecas C, así
que compila igual en las tres plataformas y usa los códecs del FFmpeg que
tengas. Los fotogramas se leen con **flujos continuos** (un proceso por medio y
tamaño que se reutiliza mientras avanzas) y una **caché LRU con límite de
memoria**. La exportación pinta cada fotograma con el compositor y lo envía
por una tubería al codificador (H.264, H.265, AV1, ProRes, VP9, GIF, WAV).

## astrofilm-analysis

| Módulo | Técnica |
| --- | --- |
| `silence` | Envolvente RMS con histéresis, duración mínima y margen. |
| `beats` | Flujo espectral (FFT), tempo por autocorrelación con corrección de octava, rejilla alineada a los ataques. |
| `loudness` | ITU-R BS.1770-4: filtro K, puertas absoluta (−70 LUFS) y relativa (−10 LU), pico real aproximado. |
| `scenes` | Diferencia de histogramas con umbral adaptativo. |
| `saliency` | Bordes + movimiento + sesgo al centro, suavizado con un muelle críticamente amortiguado en ida y vuelta. |
| `color` | Transferencia de media y desviación por canal (estilo Reinhard). |

## astrofilm-ai

- `tools.rs`: catálogo único de herramientas con esquemas JSON.
- `local.rs`: copiloto sin modelo (reglas, admite órdenes encadenadas).
- `claude.rs`: SDK oficial `anthropic`, bucle de herramientas manual,
  respaldo en servidor.
- `openai.rs`: `/chat/completions` con `tools` (Ollama, LM Studio…).
- `transcribe.rs`: `/audio/transcriptions` con marcas por palabra.
- `mcp.rs`: servidor JSON-RPC por stdio (protocolo MCP 2025-06-18).

## astrofilm (app)

egui 0.38 con un tema propio (el de la familia Astro). Un hilo pinta la vista
previa siempre con la petición más reciente; otro carga miniaturas y formas
de onda; las tareas largas (IA, análisis, exportación) trabajan sobre una copia
del proyecto y devuelven el resultado como una sola entrada del historial. El
audio se reproduce con `cpal` y su reloj manda sobre la imagen.

## Pruebas

```bash
cargo test --workspace
```

62 pruebas: modelo y edición, fotogramas clave, color, LUT, croma, transiciones,
títulos, mezcla, silencios, tempo, sonoridad, escenas, interés, copiloto local,
MCP y dos pruebas de extremo a extremo que generan vídeo con FFmpeg, quitan
silencios, exportan y comprueban el resultado.
