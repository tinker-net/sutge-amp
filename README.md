# SUTGE Amp

Amplificador de guitarra para Raspberry Pi 5 y Pisound. Reproduce capturas
**NAM A1 y A2** e **IR** de pantalla, y nada más: no emula ni imita equipos.
Motor propio en Rust, escrito desde cero. No necesita TONE3000 ni NAM Core.

Estado: **ampli, pedal, pantalla, sonidos guardados, web y botón de la Pisound**.
Faltan afinador, metrónomo y efectos.

```sh
tools/install.sh        # instala y arranca; el SUTGE anterior queda apagado, no borrado
tools/install.sh back   # vuelve al SUTGE anterior
```

- [Especificación](docs/especificacion.md)
- [Mediciones](docs/mediciones.md)
- [Pendientes](docs/pendientes.md)

```sh
cargo test
cargo build --release
target/release/sutge            # muestra las órdenes
tools/parity.sh BIBLIOTECA CARPETA_NAM_CORE   # compara todas las capturas
```

`sutge live` y `sutge serve --mute` sirven para probar sin sacar sonido.
