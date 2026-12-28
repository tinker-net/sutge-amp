# Especificación

Cada requisito tiene un código y una forma de comprobarlo.
Estado: ✔ cumplido y comprobado · ◐ parcial · ○ por hacer.

## Sonido
| Código | Requisito | Estado |
|---|---|---|
| S-1 | Solo capturas NAM A1 estándar y A2 (Full y Lite). Lo demás se rechaza con un mensaje claro | ✔ `tests/reference.rs` |
| S-2 | Cada captura suena como en NAM Core: diferencia menor de −90 dB | ✔ `tools/parity.sh` |
| S-3 | IR completos, hasta 4 s, a su nivel original y sin latencia añadida | ✔ prueba en `src/ir.rs` |
| S-4 | Nivel de entrada correcto: cada captura recibe la guitarra al nivel con que se grabó, según su `input_level_dbu`; las de Amalgam que no lo dicen, a +15 dBu; la que no se sabe, no se toca ni cambia a las demás. Pisound: +1,14 dBu a fondo de escala con GAIN al mínimo. Se ve y se apaga en la página | ✔ `src/level.rs`; falta oírlo con guitarra |
| S-5 | Sin AGC ni normalización ocultos | ✔ no existen |
| S-6 | Arranques, cambios y Stomp sin chasquidos ni restos de sonido anterior | ✔ `tests/engine.rs` |

## Tiempo real
| Código | Requisito | Estado |
|---|---|---|
| T-1 | El hilo de audio no reserva memoria, no espera y no interpreta texto | ✔ `tests/engine.rs` |
| T-2 | Buffer de 2 ms o menos por sentido, sin cortes en 8 horas | ○ |
| T-3 | Pedal A1 + ampli A1 + IR: menos del 20 % de un núcleo | ◐ sí en `bench`; en vivo, 19–23 % según el bloque |
| T-4 | La carga es uniforme: ningún bloque cuesta mucho más que la media | ✔ IR repartido |
| T-5 | Si un tamaño de buffer no se sostiene, se detecta y se dice | ✔ `src/device.rs`, `sutge check` |
| T-7 | Audio inválido nunca llega a la salida: se silencia y el sonido se recupera solo | ✔ `tests/engine.rs` |
| T-6 | Temperatura estable durante horas, lejos del límite de la CPU | ○ |

## A prueba de fallos
| Código | Requisito | Estado |
|---|---|---|
| F-1 | El audio no depende de la web: si esta cae, se sigue tocando y el botón responde | ✔ hilos separados: un fallo o abuso en la web no para el audio (`src/http.rs`); si el audio muere, systemd reinicia |
| F-2 | Un corte de luz nunca impide arrancar: escritura atómica y copia del último estado bueno | ✔ pruebas en `src/disk.rs`; falta cortar la corriente de verdad |
| F-3 | Una petición lenta o maliciosa no bloquea ni controla el ampli | ✔ límites, plazos y control de origen, `src/http.rs` |
| F-4 | Un archivo dañado se rechaza sin detener el audio | ✔ `sutge play` sigue con el sonido anterior |

## Funciones
| Código | Requisito | Estado |
|---|---|---|
| P-1 | Efectos: puerta, compresor, EQ, modulación, delay y reverb, elegidos por calidad | ◐ puerta hecha, apagada de inicio; se ajustará con guitarra |
| P-2 | Afinador preciso y metrónomo | ○ |
| P-3 | Presets con cambio sin corte y colas que siguen sonando | ✔ cambio en unos 0,2 s; las colas siguen sonando |
| P-4 | Web, botón de la Pisound y hotspot | ◐ web y botón hechos; el hotspot sigue siendo el del SUTGE anterior |

## Fuera de alcance
- Emular o modelar equipos.
- ToneX: solo en una rama experimental futura.
