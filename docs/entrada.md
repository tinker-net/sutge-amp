# Siguiente paso: ajustar la entrada

Documento de trabajo del 29-12-2026. Propone traer a SUTGE la idea de «Set the input level»
de HyperRig, escrita desde cero. Nada de esto está hecho todavía.

## Qué hace HyperRig

Según su documentación (`docs/guide/chains.md`, `levels.md`, `guitar-profiles.md`; su código
no se ha leído):

- **Input trim global.** Va antes de filtros y efectos. Se pulsa *Calibrate*, se tocan las notas
  más fuertes durante unos 5 s y *Apply* deja el pico cerca de **−12 dBFS**. Muestra un medidor
  *Raw* y otro *Trimmed*. Si *Raw* recorta, hay que bajar la señal en el origen: «el recorte
  digital no arregla el recorte del conversor».
- **Calibrar por captura.** En el bloque del ampli, ajusta el nivel que llega a esa captura
  después de los efectos previos. Escucha hasta que se para o pasan tres minutos. Solo se
  aplica al pulsar.
- **Perfiles de guitarra.** Hasta cuatro. Cada uno guarda un desfase de entrada que lleva esa
  guitarra al nivel con que se hicieron los presets. Se miden tocando los acordes más fuertes
  10 s; la primera guitarra es la referencia.
- **Medida.** Solo habla de pico. Su medida BS.1770 de 400 ms es para el volumen de salida, no
  para la entrada. No menciona `input_level_dbu`.
- **Licencia.** PolyForm Noncommercial 1.0.0. Se toman ideas, no código.

## Qué hace SUTGE hoy

- **Nivel por captura (S-4, `src/level.rs`).** Cada captura recibe la guitarra al nivel con que
  se grabó, según su `input_level_dbu`. Supone que el fondo de escala de la Pisound es
  `CARD` = +1,14 dBu, que es lo que vale **con el mando GAIN al mínimo**.
- **Master automático (`Rig::even_master`, `Rig::test_chord`, `src/rig.rs`).** Iguala el volumen
  de los presets con un acorde sintético de nivel fijo (picos 0,3 y 0,7). No es tu guitarra.

## El hueco

1. **El mando GAIN es analógico y el programa no lo ve.** Si está por encima del mínimo, todas
   las capturas reciben más nivel del correcto, tantos dB como suba el mando. El realismo de S-4
   se rompe sin avisar. Encaja con «satura enseguida y demasiado digital».
2. **Nadie mira el recorte del conversor.** Si la Pisound recorta, ningún ajuste digital lo
   arregla, y ahora no se avisa.
3. **El Master automático no conoce tu guitarra.** Con 45 de tus capturas, una guitarra 6 dB
   más floja o más fuerte que el acorde separa los presets hasta 6 dB. Los limpios cambian
   mucho y los saturados casi nada.

Ajustar la entrada no sustituye al nivel automático: le da el dato que le falta. El nivel
automático sabe cuánto quiere cada captura; ajustar la entrada dice cuánto llega de verdad.

## Propuesta para SUTGE

Diferencia de fondo con HyperRig: él normaliza toda guitarra a −12 dBFS. Así todas suenan
igual de fuertes, pero se pierde la diferencia real entre pastillas. SUTGE mide en dBu, así
que puede hacer algo más fiel: **averiguar cuánto ha subido el mando GAIN y descontarlo**.
La guitarra llega entonces a cada captura con su nivel real, esté donde esté el mando.

### 1. Conocer tu guitarra (una vez por guitarra)

Con el GAIN de la Pisound **al mínimo**, tocas fuerte unos 10 s. Con el mando al mínimo, la
escala digital es dBu conocidos, así que queda medido el nivel real de tu guitarra:

- **Pico fuerte.** El percentil 95 de los picos de ventanas de 400 ms, no el máximo absoluto,
  que depende de un golpe suelto.
- **Golpes representativos.** Tres golpes de unos 0,5 s, flojo, medio y fuerte, para el Master.

Se guarda como perfil de guitarra en `settings.json` y entra en la copia de seguridad.

### 2. Ajustar la entrada (cada vez que mueves el mando o cambias de guitarra)

Con el mando donde lo tengas, tocas fuerte 5–10 s:

- **Medidor *Raw*** con la señal tal como entra.
- **Aviso de recorte.** Si algún pico pasa de −1 dBFS: «Baja el GAIN de la Pisound: esto no se
  arregla después». Si el pico fuerte queda por debajo de −30 dBFS: «Sube el GAIN».
- **GAIN efectivo** = pico medido − pico de la guitarra conocida. `level.rs` usa
  `CARD − GAIN efectivo` en lugar de `CARD`, y cada captura vuelve a recibir su nivel real.
- **Nada cambia hasta pulsar *Aplicar*.** Antes se ve el resultado («La Pisound está unos 9 dB
  por encima del mínimo»).

Sin perfil de guitarra, se puede usar una referencia típica, una pastilla pasiva con el pico
fuerte en torno a 0 dBu. El valor exacto sale de la fase A. Así sirve también, de forma
aproximada, al estilo HyperRig.

### 3. Master automático con tu guitarra

Lo que ya estaba planeado como «paso B» de HyperRig:

- Los golpes guardados sustituyen al acorde sintético de `test_chord`.
- El pico del golpe fuerte sigue sirviendo para no pasar de `HARDEST`.
- Se recalculan solo los presets con Master automático; los que lo tengan a mano no se tocan.
- El cálculo tiene que seguir siendo rápido; hoy tarda unos 0,1 s.

### 4. Perfiles de varias guitarras (opcional, más adelante)

Hasta cuatro, y se elige cuál está enchufada. Solo si la persona usuaria lo pide.

## Cómo acercarnos, por fases

**Fase A: medir antes de programar (hace falta la guitarra).**
Con el ampli apagado en la página y sin sacar sonido:

1. Grabar 20 s de entrada con GAIN al mínimo, tocando flojo y fuerte.
2. Grabar lo mismo con el mando en su posición habitual.

Se comparan los picos con 0,3/0,7 y con lo que supone `level.rs`. Si su guitarra con el
mando habitual no se desvía, decirlo y replantear. Pedir permiso antes de empezar.

**Fase B: piezas que se pueden hacer sin guitarra, con señal sintética.**

1. **Grabación de la entrada en el motor (`src/engine.rs`).** Un búfer circular de unos 12 s,
   reservado de antemano, que el hilo de audio rellena sin bloqueos ni reservas de memoria. Un
   contador atómico dice hasta dónde está escrito. Solo funciona mientras se mide.
2. **Análisis fuera del hilo de audio (`src/level.rs`, función nueva).**
   - Picos por ventanas de 400 ms y su percentil 95.
   - Pico absoluto.
   - Detección de recorte: muestras seguidas en ±1.
   - Elección de los tres golpes.
3. **Orden HTTP (`src/serve.rs`).** `POST /api/input` con `{"do":"learn"}`, `{"do":"stop"}` y
   `{"do":"apply"}`, como las demás órdenes.
4. **`level::plan`** recibe el GAIN efectivo; sin medida, todo como hoy. Pruebas en
   `src/level.rs` y `tests/engine.rs`: el GAIN efectivo deja cada captura en su nivel real.
5. **Copia de seguridad (`src/backup.rs`).** El perfil entra en ella.

**Fase C: página (enseñar antes de instalar).**
En Settings, una sección *Input*:

- Medidor *Raw*.
- Botón *Learn my guitar* (mando al mínimo) y *Set the input* (mando donde esté), con
  cuenta atrás.
- El resultado en palabras y *Apply*.
- Un aviso en Gain staging mientras no haya medida: «El nivel supone el GAIN de la Pisound al
  mínimo».

Pruebas nuevas en `tests/page/page.js`.

**Fase D: Master con los golpes reales (paso 3).** Prueba en `tests/engine.rs` con golpes
sintéticos de distinto nivel: los presets quedan igualados.

**Fase E: oírlo con guitarra.** Limpios y saturados, A1 y A2, con y sin pedal, mando al
mínimo y subido.

## Cuidado con

- **El hilo de audio:** nada de bloqueos, reservas ni E/S. La medida se lee desde fuera.
- **No es un control automático de ganancia.** Mide una vez y coloca; no persigue la señal
  mientras se toca.
- **La forma de tocar varía ±2–3 dB entre tomas.** Por eso se usan percentiles y no el
  máximo, y el resultado se redondea a 0,5 dB.
- **No cambiar presets sin que se pulse *Aplicar*.** Sin medida, el comportamiento es el de hoy.
- **Lo ya decidido** (`docs/especificacion.md` S-4, memoria de decisiones) manda sobre este
  documento.
