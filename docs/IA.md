# Conectar la IA a AstroFilm

AstroFilm funciona entero sin IA y sin conexión. La IA es una capa opcional que
tú eliges. Todas las opciones usan **el mismo catálogo de herramientas**
(cortar, borrar tramos, títulos, looks, transiciones, quitar silencios, cortar
al ritmo, reencuadrar, normalizar, ducking, subtítulos, escenas, igualar
color…), así que el resultado es igual de fiable: el modelo decide *qué*
hacer y el código de AstroFilm lo hace. Cada petición se deshace con un solo
Ctrl+Z.

## 1. Copiloto local (por defecto)

Sin modelo ni red. Entiende frases habituales en español (y muchas en inglés),
incluso encadenadas:

```
quita los silencios, corta al ritmo, transiciones eclipse de 1 s y pon un título «Verano 2026»
versión vertical para TikTok
normaliza a -16 LUFS y baja la música cuando hablo
look cine
```

## 2. Ollama (modelo en tu PC)

1. Instala [Ollama](https://ollama.com) y descarga un modelo con herramientas,
   por ejemplo `ollama pull qwen3:8b`.
2. En AstroFilm: **Ajustes → Inteligencia artificial → Ollama**. Pulsa
   «Detectar» para elegir entre tus modelos.

Nada sale de tu equipo.

## 3. Claude (Anthropic)

AstroFilm usa el **SDK oficial de Anthropic para Rust** con el modelo
`claude-opus-5-5` por defecto (puedes escribir otro en «Modelo»).

Credenciales, por orden de preferencia:

```bash
ant auth login            # inicio de sesión en el navegador (consola de Claude)
# o bien
export ANTHROPIC_API_KEY=...
```

También puedes pegar una clave «solo para esta sesión» en Ajustes: no se
guarda en disco. AstroFilm activa el **respaldo en el servidor**
(`fallbacks: "default"`): si una petición se rechaza, la API la reintenta con
el modelo de respaldo.

## 4. Cualquier servidor compatible con OpenAI

LM Studio, llama.cpp, vLLM, OpenRouter, Groq, OpenAI… Elige «Compatible con
OpenAI», pon la URL base (por ejemplo `http://localhost:1234/v1`), el modelo y
la variable de entorno con la clave.

## Transcripción (Whisper)

Para subtítulos karaoke y edición por texto, AstroFilm habla con cualquier
servidor compatible con `/v1/audio/transcriptions` (whisper.cpp,
faster-whisper-server, Speaches, Groq, OpenAI). Con whisper.cpp:

```bash
./whisper-server -m models/ggml-large-v3-turbo.bin --port 8080
```

y en Ajustes deja `http://localhost:8080/v1`. Después: clic derecho en un medio
→ **Transcribir**, y **Títulos → Generar subtítulos**.

## Qué se envía

Al modelo (si eliges uno remoto) solo le llega la **estructura** del montaje:
nombres de archivo, pistas, tiempos, ids de clips y marcadores, más tu
petición. Nunca fotogramas ni audio. Al servidor de transcripción sí se le
envía el audio (en WAV mono a 16 kHz), y solo cuando pulsas «Transcribir».

## Servidor MCP: que un agente edite por ti

`astrofilm-cli mcp` expone las herramientas de edición por el
[Model Context Protocol](https://modelcontextprotocol.io). Además de las del
copiloto, añade `new_project`, `open_project`, `import_media`, `export`,
`render_frame` (para que el agente *vea* un fotograma), `transcribe` y `undo`.
Cada cambio se guarda en el `.astrofilm`.

**Claude Code:**

```bash
claude mcp add astrofilm -- astrofilm-cli mcp ~/Vídeos/mi-proyecto.astrofilm
```

**Claude Desktop** (`claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "astrofilm": {
      "command": "astrofilm-cli",
      "args": ["mcp", "/ruta/a/mi-proyecto.astrofilm"]
    }
  }
}
```

Después puedes pedirle a Claude cosas como «importa los clips de
~/Vídeos/viaje, quita los silencios, ponle música, exporta en vertical y
enséñame el fotograma del segundo 12».

## Desde la terminal

```bash
astrofilm-cli ai proyecto.astrofilm "quita los silencios y look cine"                 # copiloto local
astrofilm-cli ai proyecto.astrofilm "haz un tráiler de 30 s" --provider claude
astrofilm-cli ai proyecto.astrofilm "subtítulos" --provider ollama --model qwen3:8b
```
