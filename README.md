# SUTGE Amp

Amplificador de guitarra para Raspberry Pi 5 y Pisound. Reproduce capturas
**NAM A1 y A2** e **IR** de pantalla, y nada más: no emula ni imita equipos.
Motor propio en Rust, escrito desde cero. No necesita TONE3000 ni NAM Core.

Estado: **motor y cadena terminados y probados; todavía no es un amplificador
completo**. Se maneja desde la terminal (`tools/play-bass.sh`). Faltan arranque
solo, presets, botón, web, afinador, metrónomo y efectos. El SUTGE anterior (repo
`SUTGE`) sigue siendo el que se usa para tocar.

- [Especificación](docs/especificacion.md)
- [Mediciones](docs/mediciones.md)
- [Pendientes](docs/pendientes.md)

```sh
cargo test
cargo build --release
target/release/sutge            # muestra las órdenes
tools/parity.sh BIBLIOTECA CARPETA_NAM_CORE   # compara todas las capturas
```

`sutge play` empieza a −20 dB y `sutge live` tiene la salida en silencio salvo que se pida `--out-db`.
