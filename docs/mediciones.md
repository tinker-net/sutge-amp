# Mediciones

22-12-2026, Raspberry Pi 5 (2,4 GHz), Pisound 1.2, Debian 13, Rust 1.85.1.

## Exactitud frente a NAM Core
Toda la biblioteca, 1 s de notas de suaves a fuertes (`tools/parity.sh`).

| Capturas | Cantidad | Mediana | Peor |
|---|---|---|---|
| A1 | 210 | −124,3 dB | −105,5 dB |
| A2 Full | 169 | −123,2 dB | −102,6 dB |
| A2 Lite | 169 | −120,3 dB | −90,4 dB |

La peor A2 Lite es muy sensible al redondeo: frente al modelo exacto en doble
precisión, SUTGE queda a −91,3 dB y NAM Core a −91,4 dB. En las 8 capturas
comprobadas así, ambos quedan a menos de 2 dB uno del otro.

## Coste por bloque de 64 (1333 µs)
| | SUTGE anterior | SUTGE Amp |
|---|---|---|
| NAM A1 | 280 µs | 109 µs |
| NAM A2 Full | 57 µs (motor de TONE3000) | 60 µs |
| NAM A2 Lite | 14 µs | 16 µs |
| IR de 500 ms | 22 µs, picos de unos 100 | 6,5 µs, máximo 25 |

Pedal A1 + ampli A1 + IR:

| Bloque | Media | p99,9 | Máximo |
|---|---|---|---|
| 64 | 230 µs (17,2 %) | 268 µs | 279 µs |
| 32 | 118 µs (17,6 %) | 143 µs | 169 µs |
| 16 | 62 µs (18,5 %) | 82 µs | 104 µs |

## Pisound en vivo, salida en silencio
Pedal A1 + ampli A1 + IR, 7 s por prueba, **sin prioridad de tiempo real**.

| Bloque × periodos | Buffer por sentido | Cortes |
|---|---|---|
| 64 × 3 | 4 ms | 0 |
| 32 × 4 | 2,7 ms | 0 |
| 32 × 3 | 2 ms | 23 |
| 32 × 2 | 1,3 ms | no se sostiene |
| 16 × 4 | 1,3 ms | 0 |

Son pruebas cortas: indican qué merece la pena probar, no demuestran estabilidad.
En vivo el proceso tarda más que en `bench` (257 µs con 64 × 3); falta saber por
qué, y se sospecha de la frecuencia de la CPU en reposo.

## Entrada de la Pisound
- Ruido entre 20 Hz y 20 kHz: −102,7 dBFS (posición de GAIN sin anotar).
- Al abrir la entrada hay 10 ms de ceros y un transitorio de −55 dBFS que tarda
  unos 600 ms en bajar de −80 dBFS. `sutge live` ignora los primeros 200 ms.
- Según Blokas satura a 2,5 Vpp con ganancia 0 dB (+1,14 dBu), y el final del
  recorrido de GAIN actúa casi como un interruptor de +20 dB.
  Fuente: https://blokas.io/pisound/docs/audio/

### Bajo real, GAIN al mínimo
Bajo → Bonafide → Pisound, 45 s tocando normal y fuerte (`sutge level`).

- Pico más alto: −10,7 dBFS. Ninguna muestra saturada.
- Tocando, los picos suelen quedar entre −20 y −12 dBFS.
- Canal derecho, sin conectar: −110 dBFS de ruido total. En la medida anterior,
  con el GAIN en otra posición, eran −102 dBFS.

Con GAIN al mínimo sobran unos 10 dB antes de saturar. Falta repetirlo con guitarra.

### Ruido con el bajo conectado (sin resolver)
En la primera escucha se oyó un hiss. Bonafide y ampli iban con pilas; lo único
de la cadena enchufado a la red era el cargador de la Pi. `tools/noise.py`:

| Banda | Con el bajo | Entrada vacía |
|---|---|---|
| 1–5 kHz | −70 dBFS | −118 dBFS |
| 5–10 kHz | −73 dBFS | −117 dBFS |
| 10–15 kHz | −65 dBFS | sin medir |

Tonos en 14,28 kHz con copias cada 100 Hz, en 8 y 16 kHz, y armónicos de 100 Hz.
Con silencio digital a la entrada, el motor da silencio digital.
Siguiente prueba: alimentar la Pi con una batería externa.
