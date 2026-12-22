# Diseño: MetalDaze Web

El sistema que comparten todas las páginas. Sale del brief del estudio: menús de Persona 3 Reload en obsidiana y acero.

## Sistema
- Colores, fuentes, tamaños y espacios: solo desde `public/tokens.css`. Blanco, negro y metal, sin otros colores.
- Títulos y botones: Chakra Petch itálica 700, h1 y h2 en mayúsculas. Texto: DM Sans. JetBrains Mono: solo datos técnicos (versión, tamaño, núcleo, firma).
- Formas: cortes diagonales y esquinas en chaflán. Sin radios, sombras ni brillos.
- Placas de acero claro: una por página, para lo más importante.

## Controles
- Principal: `.btn`, placa blanca con chaflán, 52 px. Secundario: `.btn--linea`, el mismo en gris oscuro.
- Al pasar el cursor, una placa cruza en diagonal e invierte el texto en 200 ms.

## Movimiento
- Una sola entrada por página, en la portada. Solo `transform` y `opacity`. Con movimiento reducido todo aparece quieto.

## Variantes
- Velgrave (`public/proyectos/velgrave/`) usa los mismos tokens con Grenze Gotisch en los títulos, portada a pantalla completa y CSS propio.
