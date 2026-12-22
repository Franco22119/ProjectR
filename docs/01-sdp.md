# 1. SDP (Session Description Protocol)

> Especificación base del subsistema. Para ver diferencias con la implementación actual reparada, consultar [development/architecture.md](./development/architecture.md).

## 1.1 Introducción

El **Session Description Protocol (SDP)** es el protocolo utilizado en WebRTC para describir los parámetros de una sesión entre dos pares. Permite negociar cómo se llevará a cabo la comunicación: tipos de medios, códecs, direcciones IP, puertos y protocolos.

En ProjectR, SDP fue el punto de partida para establecer la conexión entre usuarios.

## 1.2 Investigación

- Estándar consultado: **RFC 4566** (formato y campos del protocolo SDP), junto con ejemplos de implementación.
- Se identificaron los atributos necesarios para construir mensajes en texto plano conforme a la estructura estándar.
- Define la capa de negociación inicial de WebRTC para acordar parámetros comunes entre ambos peers antes de transmitir video: códecs disponibles, transporte y configuración ICE.

## 1.3 Diseño

El módulo **SDP** (`src/components/sdp/`) se divide en tres componentes principales:

1. **Parser SDP (`parse.rs`)**
   - Transforma un mensaje SDP en texto plano a una estructura interna (`Sdp`), preservando los atributos de la sesión.
   - Divide cada línea en clave y valor, procesando ordenadamente los campos: `v=`, `o=`, `s=`, `t=`, `a=`, `m=`.
   - Valida estructura y tipos de datos; devuelve un error controlado (`SdpError`) ante líneas inválidas o malformadas.

2. **Generador de Oferta (`oferta.rs`)**
   - Construye un mensaje SDP local a partir de las capacidades locales del usuario ofertante (`CapacidadesLocales`) y los parámetros provenientes de ICE.
   - Utiliza un archivo de configuración (`config.conf`) para proveer parámetros no obtenibles localmente.
   - Incluye información de sesión, medios disponibles, atributos `BUNDLE` y sección ICE/DTLS.
   - Genera una oferta WebRTC lista para enviarse al otro usuario.

3. **Generador de Respuesta (`respuesta.rs`)**
   - Toma el SDP de oferta recibido, las capacidades locales y la configuración del creador de la oferta para producir el **SDP Answer**.
   - Negocia los códecs soportados y agrega los atributos ICE.
   - Si no hay coincidencia de códecs, la media se marca como rechazada (puerto `0`) siguiendo el estándar.
   - Garantiza compatibilidad con la oferta y establece los parámetros finales de la sesión.
