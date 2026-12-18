#!/usr/bin/env bash
# Genera medios de demostración sintéticos (sin derechos de autor) con FFmpeg.
# Uso: scripts/demo-media.sh [carpeta]   (por defecto: demo/)
set -euo pipefail
OUT="${1:-demo}"
mkdir -p "$OUT"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }

# Nebulosa: degradados morado/magenta en movimiento.
ff -f lavfi -i "gradients=s=1280x720:r=30:d=8:speed=0.02:c0=0x2a0050:c1=0x7a00ff:c2=0xff0aa0:c3=0x08001a:n=4:type=radial" \
   -f lavfi -i "anoisesrc=d=8:c=pink:a=0.02" -c:v libx264 -pix_fmt yuv420p -crf 20 -c:a aac -shortest "$OUT/nebulosa.mp4"

# Órbita: zoom fractal.
ff -f lavfi -i "mandelbrot=s=1280x720:r=30:start_scale=3:end_scale=0.6:end_pts=200:outer=normalized_iteration_count" \
   -t 8 -vf "hue=h=280:s=1.3,eq=saturation=1.4" -c:v libx264 -pix_fmt yuv420p -crf 20 "$OUT/orbita.mp4"

# Ciudad: autómata celular con color.
ff -f lavfi -i "life=s=320x180:r=30:mold=10:life_color=#ff0aa0:death_color=#12002a:mold_color=#7a00ff:ratio=0.2" \
   -t 8 -vf "scale=1280:720:flags=neighbor" -c:v libx264 -pix_fmt yuv420p -crf 20 "$OUT/ciudad.mp4"

# Presentador: patrón de prueba con voz sintética y pausas largas (para quitar silencios).
ff -f lavfi -i "flite=text='Welcome to Astro Film.':voice=slt" -af "apad=pad_dur=1.6" "$OUT/v1.wav"
ff -f lavfi -i "flite=text='The video editor written in Rust, with artificial intelligence.':voice=slt" -af "apad=pad_dur=1.4" "$OUT/v2.wav"
ff -f lavfi -i "flite=text='Remove silences, cut to the beat, and export for every screen.':voice=slt" -af "apad=pad_dur=1.0" "$OUT/v3.wav"
ff -i "$OUT/v1.wav" -i "$OUT/v2.wav" -i "$OUT/v3.wav" -filter_complex "[0][1][2]concat=n=3:v=0:a=1,aresample=48000" "$OUT/voz.wav"
DUR=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$OUT/voz.wav")
ff -f lavfi -i "testsrc2=s=1280x720:r=30:d=$DUR" -i "$OUT/voz.wav" \
   -vf "hue=h=260:s=0.8,eq=brightness=-0.05" -c:v libx264 -pix_fmt yuv420p -crf 20 -c:a aac -shortest "$OUT/presentador.mp4"
rm -f "$OUT"/v1.wav "$OUT"/v2.wav "$OUT"/v3.wav

# Música: bombo a 120 BPM + bajo + charles, 24 s.
ff -f lavfi -i "aevalsrc='0.9*sin(2*PI*(55+90*exp(-mod(t,0.5)*30))*t)*exp(-mod(t,0.5)*9) + 0.25*sin(2*PI*55*t)*(0.6+0.4*sin(2*PI*0.25*t)) + 0.08*(random(0)-0.5)*exp(-mod(t+0.25,0.5)*40)|0.9*sin(2*PI*(55+90*exp(-mod(t,0.5)*30))*t)*exp(-mod(t,0.5)*9) + 0.25*sin(2*PI*55*t)*(0.6+0.4*sin(2*PI*0.25*t)) + 0.08*(random(1)-0.5)*exp(-mod(t+0.25,0.5)*40)':s=48000:d=24" \
   -af "volume=0.6" "$OUT/musica.wav"

echo "Medios de demostración en $OUT/"
ls -la "$OUT"
