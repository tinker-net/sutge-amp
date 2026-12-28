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

### Ruido con el bajo conectado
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

Con la Pi alimentada por una batería externa (una sola medida):

| Banda | Cargador | Batería | Diferencia |
|---|---|---|---|
| 20 Hz–1 kHz | −66,5 dBFS | −82,5 dBFS | −16 dB |
| 1–5 kHz | −70,1 dBFS | −87,7 dBFS | −18 dB |
| 5–10 kHz | −71,5 dBFS | −82,7 dBFS | −11 dB |
| 10–15 kHz | −65,2 dBFS | −73,7 dBFS | −9 dB |
| 15–24 kHz | −73,6 dBFS | −82,9 dBFS | −9 dB |

Los tonos de 14,28 y 8 kHz bajan 9–11 dB pero siguen, con copias cada 100 Hz y
toda la cadena a pilas: hay otra fuente de ruido de red, captada por el aire.
Falta repetir cargador y batería sin mover el bajo, para confirmar la mejora.

Origen del resto, con batería, tono abierto y sin mover nada (Jazz Bass pasivo;
una a tres medidas por posición):

| Banda | Dos pastillas | Solo puente | Solo mástil | Volúmenes a cero |
|---|---|---|---|---|
| 20 Hz–1 kHz | −83 | −83 | −80 a −84 | −84 |
| 1–5 kHz | −88 | −87 | −86 a −88 | −107 |
| 5–10 kHz | −76 a −83 | −87 a −89 | −90 a −92 | −111 a −112 |
| 10–15 kHz | −75 | −78 | −77 a −79 | −103 |

- Por encima de 1 kHz el ruido entra en el bajo, antes de los volúmenes.
- Por debajo de 1 kHz no depende de los volúmenes: entra después.
- Dos pastillas no cancelan nada, lo que hace pensar en captación eléctrica, la
  que se reduce apantallando. Sin comprobar.

## Cadena: cambios en silencio
24 pedales reales contra un Marshall Super Bass a tope, con IR. En reposo hay
−121 dBFS.

| | Pico |
|---|---|
| Pisar el pedal | −121 dBFS |
| Cambiar de sonido | −120 dBFS |

Antes de restar la continua que cada captura de pedal da en reposo, pisar llegaba
a −50 dBFS en el peor. El SUTGE anterior dejaba −22,6 dBFS con el TS808.

Un sonido nuevo escucha 171 ms antes de entrar y se funde en 20 ms: el cambio
tarda unos 190 ms, más la carga del archivo.

En vivo (32 × 4, sin tiempo real, en silencio), 12 cambios seguidos: 2 cortes y
el bloque más lento, 381 de 666 µs. Falta repetirlo con tiempo real.

## Pisound sola con el cargador de pared
Sin nada en la entrada: entre −114 y −121 dBFS por banda. El cargador no ensucia
la tarjeta por sí mismo.

## Umbral de la puerta
La puerta compara picos por debajo de unos 1,5 kHz, no el nivel medio. Con el
bajo en reposo y el cargador, el medio era −66 dBFS y los picos, −55. Por eso un
umbral fijo de −55 no servía. La tecla `n` de `sutge play` mide el ruido 3 s y
pone el umbral 9 dB por encima de lo que oye la puerta.

## Ruido mientras suena la nota
Primera prueba de la cadena con bajo y tiempo real (32 × 4): 0 cortes, bloque más
lento 227 de 666 µs. La puerta calla en reposo, pero el ruido vuelve al tocar.

Con el cargador, entre 20 Hz y 5 kHz domina la red (múltiplos de 50 Hz: −68 dBFS;
resto: −77,5). Los pitidos de 14 kHz no importan: cortar a 7 kHz gana 0,3 dB tras
el IR. Un peine de 50 Hz gana 3–4 dB y pisa notas del bajo; descartado.

`src/clean.rs` cierra por bandas lo que la nota ya no ocupa. Ruido grabado del
bajo más una nota sintética de 55 Hz, dB(A) tras ampli e IR, antes → después:

| | 0–0,5 s | 0,5–1 s | 1–2 s | 2–3 s |
|---|---|---|---|---|
| Limpio | −51 → −55 | −52 → −57 | −51 → −68 | −52 → −70 |
| Crunch | −44 → −45 | −44 → −46 | −43 → −57 | −43 → −59 |
| Limpio + TS808 | −31 → −39 | −31 → −43 | −31 → −50 | −31 → −51 |

La nota cambia menos de 1 dB(A). El ruido se aprendió de la misma grabación con la
que se midió, así que en la práctica puede rendir algo menos.

Al volver de batería a cargador, 1–5 kHz pasó de −88 a −72 dBFS: el cargador es
la causa principal de esa banda.

### Corrección tras oírlo con el bajo
La limpieza a fondo sonaba «como a olas» y la puerta (60 dB en 0,3 s) cortaba las
notas. Medido con 35 s de bajo real:

| | Ruido quitado >1 kHz | Ondas (1,5–15 Hz) | Puerta, de −3 a −30 dB |
|---|---|---|---|
| Primera versión | 23 dB | 3,05 dB | 30 ms |
| Sin limpieza, puerta de 1,5 s | 0 | 1,16 dB | 1,9 s |
| Actual: tope de 0,75 por banda | 6 dB | 1,39 dB | 1,8 s |

- Con este bajo, en 26 de 29 s no hay más que ruido por encima de 1 kHz. Toda
  limpieza que abra y cierre a fondo lo hará subir y bajar con cada nota.
- Restar el ruido de red aprendido solo sirve por debajo de 1 kHz. El que se oye
  tras el ampli está entre 2 y 8 kHz y no se repite de un ciclo a otro.
- Conclusión: la limpieza queda suave y apagada de inicio. El ruido hay que
  quitarlo en su origen, que es sobre todo el cargador (16 dB).

La limpieza de ruido se retiró: incluso suave, aportaba poco y estropeaba la nota.
Está en el historial de git (`src/clean.rs`).

## Aparato (`sutge serve`)
En silencio y sin tiempo real, 32 × 4:

| | |
|---|---|
| Desde lanzarlo hasta sonar | 0,24 s |
| Cargar otro sonido | 19 ms de media, 23 máximo |
| Pisar el pedal | menos de 1 ms |
| Tras `kill -9` | 0,25 s, con lo guardado |
| Archivo de estado roto | usa la copia anterior |
| Tarjeta ocupada por otro programa | espera y vuelve sola |
| 6 s de peticiones sin pausa desde 3 clientes | 34 cortes; falta medirlo con tiempo real |

## Frente a SUTGE 0.8, preset a preset
`tools/compare.py`: misma guitarra sintética por los dos motores, 49 presets.
45 difieren menos de −80 dB (la mayoría, −92 a −99). El resto, explicado:

- Compresor, −40 dB: solo el primer cuarto de segundo. El antiguo arranca con el
  detector a −20 dBFS; el nuevo, en reposo. Después, −75 a −83 dB.
- Reverb Room, −30 dB, mismo nivel: es redondeo. El propio código C++ antiguo
  compilado con y sin FMA difiere de sí mismo −19 dB.

Tu preset (TS808 + Super Reverb A1 + FTWN 212): −90 dB.

## Pisound: el reparto del buffer
Tiempo real para terminar un bloque antes de un corte (peor caso, 4 s por fila):

| Buffer | Retardo | Margen |
|---|---|---|
| 64 × 3 | 4,0 ms | 0,93 ms |
| 32 × 6 | 4,0 ms | 2,2 ms (1 % peor) |
| 64 × 2 | 2,7 ms | cortes continuos |
| 32 × 4 | 2,7 ms | 0,86 ms |
| 64 × 4 | 5,3 ms | 2,26 ms |
| 32 × 8 | 5,3 ms | 3,5 ms |

El controlador se queda unos dos periodos. Por eso `src/device.rs` reparte el
retardo pedido en trozos de 32 hasta 256 muestras, y de 64 a partir de ahí.

Cuando hay un corte, la CPU que lo atiende se queda unos 50 ms ocupada; parece
la espera del controlador DMA al parar. Sin la tarjeta en marcha no ocurre. Un
corte se oye: hay que evitarlos, no recuperarse deprisa.

40 cambios seguidos entre cuatro sonidos pesados, en silencio y **sin** tiempo real:

| | Cortes |
|---|---|
| 64 × 3 | 11 a 13 |
| 64 × 3 con la CPU fija a 2,4 GHz | 0 |
| 32 × 6 | 3 a 4 |

En los que quedan, el bloque calcula 0,4–0,9 ms pero tarda 2,7–4,4: el sistema le
quita la CPU. Falta repetirlo con tiempo real, que es lo que hace el instalador.

## API frente a SUTGE 0.8
Los dos servidores a la vez, 22 peticiones: mismos códigos y mismos campos. El
nuevo añade `telemetry.realtime` y `telemetry.faults`.

Copia de seguridad de la biblioteca (202 MB): 5 s, antes 20.

## Botón y Stomp
36 pulsaciones seguidas (Stomp, preset, audio; con audio encendido, apagado y con
el afinador) en los servidores de 0.8 y 1.0: respuestas idénticas.

Pisar 12 pedales reales ante amplis A2 y dos IR (`real_pedals_switch_silently`):
en silencio, por debajo de −160 dBFS; sonando una nota, lo que añade equivale a
un salto de unos −74 dBFS como mucho. La pulsación física falta probarla a mano.

## Uso normal: ampli A2 y dos IR
Instalado, con tiempo real, 8 combinaciones: 9 % del tiempo, 1,1 W y 0 cortes con
4,0 y con 2,7 ms de buffer. Se queda en 64 × 3 (4 ms) por decisión de uso.

## Efectos nuevos
Sustituyen a los de 0.8 en modulación, eco analógico, eco de cinta y reverbs.
Coste en puntos de CPU de un núcleo, con ampli A2 aparte (`tools/effects.py`):

| | Antes | Ahora |
|---|---|---|
| Room | 2,3 | 0,5 |
| Hall | 0,3 | 0,5 |
| Plate | 0,2 | 0,5 |
| Spring | 0,7 | 0,7 |
| Eco de cinta, mono | 1,2 | 0,4 |
| Eco analógico, mono | 0,2 | 0,4 |

- Con el mando en 1,5 s, duración a 1 kHz: Room 1,48; Hall 1,48; Plate 1,59;
  Spring 1,45. Antes: 1,70; 1,93; 1,84; 1,60.
- La Plate tarda 48 ms en ser densa (antes 348) y abre en estéreo: parecido entre
  lados 0,02 (antes 0,90).
- Spring: picos de 14,6 dB, más que la antigua (11,2). Falta juzgarla de oído.
- Phaser con la mezcla de inicio: 9,7 dB de movimiento (antes 0,9). Trémolo: 3,9
  (antes 1,7).
- Todo medido con señales, no de oído.

## Instalación rechazada, 22-12-2026
La comprobación, más dura que la de la versión instalada, dio al menos un corte con
tiempo real. Repetida sin él: 3 cortes, con 0,46–0,53 ms de procesador por bloque
de 1,33 ms; el sistema tuvo parado al motor. Ahora solo rechaza si el motor es
lento o hay más de 2 cortes, y cada corte queda explicado, también en el registro
del servicio (`journalctl -u sutge-amp`). Falta saber la causa con tiempo real.

## Nivel de entrada de las capturas
- 168 A2 declaran +15 dBu. Las 186 A1 y los pedales no dicen nada; Amalgam publica
  «typically around +15 dBu» (amalgamcaptures.com/faq).
- 30 amplis están en A1 y A2. Diferencia de nivel entre formatos: mediana −0,1 dB
  comparando la señal y −0,7 dB comparando dónde comprimen; media +0,8 ± 1,1 dB.
  Una captura suelta se desvía hasta 15 dB (desviación típica 6): no se puede deducir una a
  una, solo en conjunto.
- Con las fichas (23-12-2026): 9 parejas A1/A2 del mismo ampli con los mandos iguales o casi
  (Imperial y Super Reverb). La A1 necesita entre 3 y 18 dB más para comprimir igual, sin un valor
  común ni dentro de un pack. Con la misma etiqueta (Clean, Edge, Crunch; 6 parejas), entre −7 y
  +7 dB, en torno a cero. Se deja +15: conserva lo que promete la etiqueta.
- MASTER automático con un limpio y 268 IR (mezclas): entre 6,7 y 9,9; ninguno llega al tope.
- Corrección en la Pisound: 1,14 − 15 = −13,9 dB. Super Reverb VB Clean WRM, nota a
  −10 dBFS: distorsión de 17,9 a 2,3 % (A2) y de 19,8 a 1,1 % (A1); 9 y 7 dB menos
  de volumen.

## Cortes de la comprobación: dos causas
Reproducidos con la memoria y el disco ocupados, como tras compilar
(grabación del planificador con ftrace):
1. Paradas de hasta 58 ms dentro del motor con menos de 1 ms de procesador: `kcompactd`
   mueve páginas, también las bloqueadas, y el audio espera en `migration_entry_wait` si
   toca una. Con `vm.compact_unevictable_allowed=0` no se repite (3 pasadas);
   bloqueos de memoria del hilo, de 24 a 2. Lo pone el servicio al arrancar y lo
   devuelve a 1 al parar.
2. Al cambiar entre dos sonidos pesados corren los dos a la vez 170 ms: 0,75–0,86 ms
   por bloque de 0,67. La estimación se hace al cargar y se queda corta con la memoria
   ocupada. Si un bloque pasa del 70 % de su tiempo, el cambio sigue por turnos.
3. `kcompactd` también trabaja por adelantado y frena a todos los núcleos: con un cambio
   de sonido, el motor pasó del 56 % a atascarse 8 ms. Con `vm.compaction_proactiveness=0`
   no se mueve ninguna página y no hay cortes con la misma carga. También lo pone el servicio.

Tras un corte, el controlador de la tarjeta retiene un procesador 50,0 ms (tasklet) y el
sistema los apunta a quien estuviera allí: no son del motor. Descartado: la frecuencia del
procesador; decidirla cada 10 ms no cambia nada.

## Match Gain, puerta y página
- Match Gain solo corrige la ganancia: el volumen que quita (unos 7–9 dB en un limpio)
  se recupera con MASTER. La compensación automática se retiró: mezclaba dos cosas.
- MASTER con un acorde fuerte (−3 dBFS), un ampli y dos IR, 51 amplis con Match Gain: el pico
  llega al límite en 3,4 de mediana (1,8 el más fuerte, 10 el más flojo). 2 es seguro casi siempre.
  Desde el reparto nuevo del mando (nivel = posición^2,3) esas posiciones son 6,3, 4,7,
  10 y 5,0; los presets no cambian.
- FRFR del dueño: HeadRush FRFR-GO, entrada de línea mono, máximo «0 dB» (la guía no dice
  la unidad). La Pisound da hasta 2,1 Vrms (+8,7 dBu): puede sobrar nivel.
- Puerta: escucha entre 90 y 1500 Hz, abre en el umbral y cierra 6 dB por debajo.
  Al apagar la cuerda baja 60 dB en menos de 0,4 s; una nota que se apaga sola no
  tiembla. Un zumbido de 50 Hz a −44 dBFS y un pitido de 14 kHz a −34 no la abren con
  el umbral en −50. Solo con señales sintéticas; el ruido que suena bajo la nota
  sigue ahí.
- `tools/page.sh`: 30 comprobaciones con la página real y un DOM simulado. No prueba
  el aspecto.

## MASTER automático
Al elegir captura o IR se tocan por dentro dos acordes sintéticos, normal (−10,5 dBFS) y
fuerte (−3 dBFS), y se coloca MASTER para igualar la sonoridad (0,12, con filtro parecido
al oído) sin que el fuerte pase de 0,9. Con 89 amplis y dos IR: sin él, 33 dB entre el más
fuerte y el más flojo; con él, el 8 % queda por debajo del objetivo para no saturar
(el peor, 8 dB). Posiciones habituales, de 3,4 a 8. Es una estimación, sin oído de nadie.

Hay dos valores, sin el pedal del interruptor y con él (22-12-2026). Antes había uno solo,
el del pedal puesto, y al quitarlo un limpio caía 14,5 dB de media (hasta 26). Con 21
pedales: el pedal suena 3 dB más fuerte como mucho y ningún pico pasa de 0,9. El cambio va
con el fundido del pedal y antes del eco y la reverb. Al mover GAIN, el EQ, los efectos o
los niveles se busca otra vez medio segundo después, sin parar el sonido.

## CPU que muestra la página, 23-12-2026
`/proc/stat` mira cada 4 ms si el procesador trabaja, y 4 ms son justo 6 bloques de 32: ve
siempre el mismo momento del bloque. Con el mismo sonido (pedal y ampli A1, dos IR) daba entre
0,9 y 21,6 %; el tiempo trabajado de `/proc/schedstat`, entre 6,0 y 8,8 %. Se usa este. Los
porcentajes de SUTGE 0.8 tenían el mismo defecto y no sirven para comparar.

## Pedal que no dice su nivel, 28-12-2026
Una sola captura sin nivel desactivaba la corrección de toda la cadena: el ampli recibía la guitarra
como sale de la Pisound, también con el pedal apagado. Ampli de prueba a +12 dBu, en un emulador:

| Delante del ampli | Antes | Ahora |
|---|---|---|
| Nada, o un pedal que dice su nivel, apagado | 0 dB | 0 dB |
| Un pedal que no lo dice, apagado | +10,9 dB | 0 dB |

Con un ampli a +15 dBu eran 13,9 dB. El pedal sin nivel sigue oyendo la guitarra igual que antes. Los
presets con uno así suenan ahora más limpios; lo de antes se recupera subiendo GAIN. Falta oírlo.
