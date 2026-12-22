# SUTGE Amp

Amplificador de guitarra para Raspberry Pi 5 y Pisound. Reproduce capturas
**NAM A1 y A2** e **IR** de pantalla: no emula equipos. Es un solo programa en
Rust: motor, efectos, afinador, metrónomo, biblioteca y servidor web. La página,
los cuatro presets y el botón son los de SUTGE 0.8. **Arranca siempre en silencio.**

```sh
tools/install.sh        # comprueba el audio en silencio, instala y arranca
tools/install.sh back   # vuelve al SUTGE anterior, que solo queda apagado
```

La primera vez trae presets y biblioteca de `~/.local/share/sutge` sin tocarlos.

- [Especificación](docs/especificacion.md)
- [Mediciones](docs/mediciones.md)
- [Pendientes](docs/pendientes.md)

```sh
cargo test
tools/compare.py                              # ampli, tono y compresor contra SUTGE 0.8
tools/parity.sh BIBLIOTECA CARPETA_NAM_CORE   # cada captura contra NAM Core
target/release/sutge                          # muestra las órdenes
target/release/sutge check                    # la tarjeta real, en silencio
tools/page.sh BIBLIOTECA                      # maneja la página entera en silencio (node)
tools/effects.py                              # duración, densidad y coste de cada reverb
```
