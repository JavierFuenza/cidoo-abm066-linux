# cidoo

Configura el teclado **CIDOO ABM066** desde Linux con una interfaz de terminal que se usa con el mouse. No necesitas Wine ni el programa de Windows.

*A mouse-driven terminal UI to configure the CIDOO ABM066 keyboard on Linux: upload images and GIFs to its LCD screen and sync its clock.*

## Qué hace

- **Pantalla:** sube fotos o GIFs a Custom1 y Custom2.
  - Formatos: GIF, PNG, JPEG, WebP y BMP.
  - Tiene un explorador de archivos y una vista previa animada. En Kitty, Sixel o iTerm2 la vista previa muestra los píxeles reales; en otras terminales usa bloques de color.
  - La vista previa ya está reducida a los colores RGB565 de la pantalla, así que muestra lo mismo que verás en el teclado.
  - Opciones de imagen: ajuste (rellenar, completa o estirar), rotación, tramado Floyd–Steinberg y número máximo de cuadros.
  - Velocidad de la animación: la del teclado, la del GIF o una fija.
- **Reloj:** muestra la hora del teclado junto a la del PC y las sincroniza. Solo escribe los bytes de la hora.
- **Seguridad:**
  - Pide confirmación antes de escribir y muestra el progreso, con un botón para cancelar.
  - Comprueba que cada escritura de configuración cambie solo los campos esperados, y la vuelve a leer para verificarla.
  - Si se pierde una respuesta, reintenta el paquete. Los paquetes de imagen llevan su posición en la memoria, así que reenviarlos no daña nada.
  - Guarda una copia de la configuración en `~/.local/share/cidoo/`.
  - No escribe si el programa de Windows está abierto, por ejemplo bajo Wine.
- **Teclas** (protocolo VIA, por cable o con el dongle):
  - Dibuja el teclado Alice con lo que hace cada tecla en cada capa.
  - Haz clic en una tecla y elige su nuevo valor en la paleta: letras, F1–F24, navegación, modificadores, multimedia, teclado numérico, capas (MO, TG, TO, OSL, TT, DF), las teclas propias de CIDOO (2.4G, Bluetooth 1–3, control de la pantalla…) luces y macros.
  - El cambio se escribe al instante y se vuelve a leer para confirmarlo. Si el firmware no acepta el código, el programa avisa. Se puede deshacer con `z`.
  - Al leer el mapa guarda un respaldo automático en `~/.local/share/cidoo/`. También puedes exportar el mapa a JSON y restaurarlo desde un archivo.
- **RGB:** elige el efecto de luz (los 19 del teclado) y ajusta brillo, velocidad y color, con colores predefinidos. Cada cambio se guarda al instante.
- **Macros** (protocolo VIA):
  - Edita las macros del teclado como texto, igual que en VIA: `Hola{KC_ENT}` escribe «Hola» y toca Enter; `{KC_LCTL,KC_C}` mantiene Ctrl y toca C.
  - También acepta `{+KC_LSFT}` y `{-KC_LSFT}` para mantener o soltar una tecla sola, nombres cortos como `{ent}`, `\{` para escribir una llave, y la ñ y la Ñ, que se escriben con la tecla que la distribución `cidoo` convierte en ñ (`KC_NUBS`).
  - Botones para insertar Enter, Tab, Ctrl+C, Ctrl+V y otras combinaciones, y una lista de lo que hace la macro paso a paso.
  - Los cambios quedan como borrador hasta que pulsas «Guardar», que reescribe todas las macros y las vuelve a leer para confirmarlas.
  - Al leerlas guarda un respaldo automático en `~/.local/share/cidoo/`; también se pueden exportar y restaurar.
  - Para usar una macro, asígnala a una tecla en la pestaña Teclas, categoría Macros. Este protocolo no tiene pausas dentro de las macros ni puede escribir letras con tilde.

## Requisitos

- Para la pantalla y el reloj, conecta el teclado **por cable USB**, con el interruptor en *WIRED*. Por el dongle de 2.4 GHz la pantalla no se puede configurar. Las teclas, las luces y las macros funcionan por cable y deberían funcionar también con el dongle.
- Necesitas permiso para usar el dispositivo hidraw sin root. Crea `/etc/udev/rules.d/60-cidoo.rules` con este contenido:

  ```
  KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="320f", ATTRS{idProduct}=="5055|5088", MODE="0660", TAG+="uaccess"
  ```

  Luego desconecta y vuelve a conectar el teclado. La misma regla sirve para usar VIA en el navegador.

## Instalación

Necesitas Rust 1.88 o más reciente.

```sh
cargo install --git https://github.com/JavierFuenza/cidoo-abm066-linux
# o, desde una copia local:
cargo build --release && install -m 755 target/release/cidoo ~/.local/bin/
```

## Uso

```sh
cidoo                 # abre la interfaz
cidoo mi-animacion.gif  # abre la interfaz con el archivo ya cargado en Custom1
cidoo --tab=teclas    # abre directamente una pestaña: pantalla, reloj, teclas, rgb o macros
cidoo --debug 2> /tmp/cidoo.log   # guarda los paquetes enviados y recibidos en /tmp/cidoo.log
```

Todo se puede hacer con el mouse. También hay atajos de teclado:

| Tecla | Acción |
|---|---|
| `1`–`5`, `Tab` | cambiar de pestaña |
| `o` / `p` | elegir archivo para Custom1 / Custom2 |
| `a` / `g` / `d` | ajuste / rotación / tramado |
| `u` | subir al teclado |
| `h` | sincronizar la hora |
| `r` | volver a leer el teclado |
| `z` | deshacer el último cambio de tecla (pestaña Teclas) |
| `↑` / `↓` | elegir macro (pestaña Macros) |
| `Enter` o `e` | escribir en la macro; `Enter` o `Esc` para terminar |
| `s` | guardar las macros en el teclado |
| `q`, `Esc` | salir (o cancelar el diálogo abierto) |

En el teclado, `Fn+Enter` cambia lo que muestra la pantalla, por ejemplo Custom1 o Custom2.

> ⚠️ Cada subida **reemplaza Custom1 y Custom2 juntos**, porque comparten la misma memoria. Las animaciones de fábrica no se pueden leer de vuelta ni recuperar.
>
> Si una subida se interrumpe, la pantalla puede verse incompleta. Basta con volver a subir.

## Protocolo

La pantalla usa una interfaz HID propia del fabricante (página de uso `0xFF1C`, uso `0x92`).

**Paquetes:**
- Son reportes de 64 bytes con id `0x04`.
- La suma de verificación es la suma de los bytes 3 a 63 en 16 bits, little-endian.
- Las respuestas traen el estado en el byte 7.

**Comandos:**

| Comando | Qué hace |
|---|---|
| `0x01` / `0x02` | inicio / confirmación |
| `0x05` / `0x06` | leer / escribir el registro de configuración de 48 bytes |
| `0x23` | preparar la memoria de imágenes |
| `0x21` | datos de imagen, en trozos de 24 bytes con la posición en 3 bytes |

**Registro de configuración:**

| Byte | Campo |
|---|---|
| 34 | cuadros de Custom1 |
| 35–41 | hora en BCD: segundos, minutos, hora, día de la semana (0 = domingo), día, mes, año |
| 43–44 | milisegundos por cuadro |
| 46 | cuadros de Custom2 |

**Formato de cada cuadro:**
- Ocupa 32768 bytes.
- La imagen se guarda apaisada en 160×96 puntos, en RGB565 big-endian: 320 bytes por fila y relleno al final.
- Para pasar de la imagen vertical de 96×160 a la memoria: el punto (x, y) de la memoria es el punto (95 − y, x) de la imagen.

Las teclas y las luces usan el protocolo VIA versión 9 (página de uso `0xFF60`, uso `0x61`, reportes de 32 bytes), con la numeración antigua de códigos de QMK. Las teclas propias de CIDOO usan los códigos `0x5F80` a `0x5F8B`. Las macros M0–M15 son `0x5F12` a `0x5F21`; se guardan todas juntas en un búfer, cada una terminada en un byte 0, con texto ASCII y los prefijos 1, 2 y 3 seguidos de un código de tecla para tocarla, mantenerla o soltarla (comandos `0x0C` a `0x10`). La forma del teclado viene de la definición VIA que publica CIDOO ([`assets/abm066-via.json`](assets/abm066-via.json)).

Los detalles están en [`src/protocol.rs`](src/protocol.rs), [`src/config.rs`](src/config.rs), [`src/screen.rs`](src/screen.rs) y [`src/frames.rs`](src/frames.rs), [`src/via.rs`](src/via.rs), [`src/keycodes.rs`](src/keycodes.rs), [`src/macros.rs`](src/macros.rs) y [`src/layout.rs`](src/layout.rs).

## Créditos

Este programa es una implementación nueva, basada en lo que otros descubrieron del protocolo:

- [ricardobeat/cidoo-abm066-tool](https://github.com/ricardobeat/cidoo-abm066-tool): documentación del protocolo de la pantalla y pruebas en el teclado real.
- [irxd/image-custom-tool-cidoo-abm066](https://github.com/irxd/image-custom-tool-cidoo-abm066): primera herramienta para subir imágenes.
- [geokkjer/abm066-lcd-clock](https://github.com/geokkjer/abm066-lcd-clock): sincronización del reloj.
- [VIA](https://github.com/the-via/app): protocolo de teclas, luces y macros, tabla de códigos y forma de leer la definición del teclado.
- CIDOO: definición VIA del ABM066 (`assets/abm066-via.json`), descargada de su sitio web.

No tiene relación con CIDOO. Úsalo bajo tu propio riesgo.

## Licencia

MIT
