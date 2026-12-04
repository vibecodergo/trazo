# Estado de la tanda 4

| Punto | Estado | Commit |
|---|---|---|
| 1. Opciones de trazo | hecho, pendiente de revisión (alineación dentro/fuera aplazada, D24) | 341c1e6 |
| 2. Editar nodos | pendiente | |
| 3. Lápiz | pendiente | |
| 4. Importar SVG | pendiente | |
| 5. Booleanas | pendiente | |
| 6. Máscaras de recorte | pendiente | |

## Evidencias

- `paridad-trazo-png.png` (PNG de Trazo) y `paridad-trazo-svg-en-chromium.png` (el SVG
  exportado del mismo documento, renderizado en Chromium a 480×320): discontinuo,
  punteado, extremos y uniones. 0,24 % de píxeles con diferencia > 16 por canal,
  2 píxeles > 48 y 0 > 96 (Evaluador, punto 1).
- Punto 1 devuelto por el Evaluador: un patrón diminuto ([1e-4, 1e-4]) tarda 87 s en
  rasterizar y el SVG lo redondea a continuo. Corrección en curso.
