# Tanda 3: completar F1 (diseño)

Documento de trabajo. Las decisiones definitivas pasan a `DECISIONES.md` (D17 en
adelante) separando **verificado** (leído en el código fuente de egui/eframe 0.38 en
`~/.cargo/registry`) de **hipótesis**. El avance está en `docs/tanda3/estado.md`.

Reglas de siempre: toda edición por `TrazoApp::edit()` y un gesto = una entrada de
historial; las formas bloqueadas no cambian de geometría (con prueba); nada de botones
falsos; nada de repintado continuo ni hilos; un solo rasterizador; no copiar nombres,
iconos ni textos de otros productos.

## 1. Pegar en el mismo sitio
- `Action::PasteInPlace`: pega con desplazamiento cero aunque haya una copia idéntica
  debajo. Menú Editar «Pegar en el mismo sitio», atajo Ctrl+Shift+V (comprobar en
  egui-winit cómo llega: si llega como `Event::Paste`, distinguirlo por los modificadores
  del frame y anotarlo en DECISIONES).
- Prueba: copiar, pegar en el sitio dos veces → dos copias con geometría idéntica a la
  original; una entrada de historial cada una.

## 2. Voltear horizontal y vertical
- `ops::flip(doc, ids, ops::Axis)`: espejo respecto al centro del bbox de la selección
  (todas las unidades a la vez); salta bloqueadas. `Rect`/`Ellipse` siguen siendo
  rectángulos normalizados; en rutas se espeja también cada manija.
- Menú Objeto «Voltear en horizontal» (Shift+H) y «Voltear en vertical» (Shift+V).
- Pruebas: dos volteos devuelven el documento original; bbox de la selección igual;
  bloqueadas intactas; una entrada de historial.

## 3. Búsqueda de capas por nombre
- Campo de texto encima de la lista de Capas; filtra filas por subcadena sin distinguir
  mayúsculas; botón para limpiar solo cuando hay texto. Sigue usando la lista
  virtualizada (`show_rows`) sobre las filas filtradas. No cambia el documento.
- Pruebas: con «elip» solo quedan las filas cuyo nombre lo contiene; los atajos no se
  disparan con el campo enfocado.

## 4. Rotación
- Decisión: **la rotación se aplica a los puntos** (no se guarda un ángulo). `Line` y
  `Path` giran sus puntos y manijas; `Rect` y `Ellipse` se convierten en `Path`
  equivalente (rect: 4 nodos rectos cerrados; elipse: `geom::ellipse_cubics`) salvo con
  ángulos múltiplos de 90°... no: para que el resultado sea predecible, solo un giro de
  180° deja un `Rect`/`Ellipse` como tal; 90°/270° intercambian ancho y alto y también
  se quedan como `Rect`/`Ellipse`; cualquier otro ángulo convierte a `Path`.
  Ventaja: render, hit-test, SVG y PNG no cambian y siguen coincidiendo; sin cambio de
  esquema. Coste: un rectángulo girado 30° deja de editarse como rectángulo.
- `ops::rotate(doc, ids, center, radians)`; salta bloqueadas.
- Lienzo: tirador circular encima del borde superior de la selección; `Gesture::Rotate`
  gira desde la copia inicial en cada frame (sin acumular error); Shift ajusta a pasos de
  15°. Usa la caché de capas como mover/escalar. Una entrada de historial por gesto.
- Menú Objeto: «Girar 90° a la derecha» / «Girar 90° a la izquierda».
- Pruebas: 4×90° devuelve el original (con tolerancia); 90° de un rect intercambia ancho
  y alto del bbox; 30° convierte a ruta y el hit-test coincide con el render; Shift da
  múltiplos de 15°; bloqueadas no giran; un gesto = una entrada.

## 5. Rejilla y ajuste
- Preferencias de la aplicación (no del documento): `GridSettings { visible, size,
  snap_grid, snap_guides }`, tamaño por defecto 10.
- `geom::snap_value(v, step)` y una función pura de ajuste de un `Rect` desplazado que
  elige el menor desplazamiento que lleva un borde o el centro a una línea de rejilla o
  guía dentro de una tolerancia en píxeles de pantalla.
- Se aplica al crear (punto), mover (bbox de la selección) y escalar (punto del tirador).
  Alt durante el gesto lo desactiva temporalmente.
- La rejilla se dibuja con el `Painter` encima de la textura; no va al PNG ni al SVG; se
  omite cuando las líneas quedarían a menos de 6 px.
- Menú Ver: «Mostrar rejilla», «Ajustar a la rejilla», «Ajustar a las guías», «Mostrar
  reglas».

## 6. Reglas y guías
- Reglas de 18 px arriba y a la izquierda del lienzo, dibujadas con el `Painter`, con
  marcas en unidades de mundo que se adaptan al zoom.
- Arrastrar desde una regla crea una guía; arrastrar una guía de vuelta a la regla la
  borra; arrastrarla la mueve. Las guías son del documento:
  `Document.guides: Vec<Guide { axis, pos }>` con `#[serde(default, skip_serializing_if
  = "Vec::is_empty")]`, editadas por `edit()` (deshacibles). `SCHEMA_VERSION` pasa a 3
  (una versión anterior de Trazo las descartaría sin avisar), migración 2→3 trivial,
  fixture v2 y prueba. `validate_and_repair` descarta guías no finitas.
- No se exportan.
