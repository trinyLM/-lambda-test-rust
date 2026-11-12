# AGENTS.md - Contexto y Reglas del Proyecto (`lambda-test-rust`)

## Propósito del Repositorio
Este repositorio (`lambda-test-rust`) es un proyecto de aprendizaje práctico paso a paso sobre **AWS Lambda con Rust** y su flujo de compilación cruzada, despliegue e infraestructura como código (IaC) en AWS usando **Cargo Lambda**, **AWS CLI** y **Terraform**.
Parte de la plantilla reutilizable que construimos previamente para Python, adaptándola ahora al ecosistema de **Rust** (`provided.al2023` + binario `bootstrap`).

## Reglas de Trabajo para el Agente
- Explicar los conceptos de AWS, IAM, Lambda, Rust (`cargo-lambda`) y Terraform paso a paso de forma clara, didáctica y concisa.
- Mantener actualizados `README.md` y `AGENTS.md` conforme avancemos con nuevos conceptos, comandos y configuraciones en las sesiones.
- No saltar pasos: ir verificando cada etapa con el usuario antes de pasar a la siguiente.

## Diferencias Clave: AWS Lambda en Python vs Rust (Ya explicado)
| Característica | AWS Lambda en Python | AWS Lambda en Rust |
| :--- | :--- | :--- |
| **Tipo de lenguaje** | Interpretado (se sube `.py`). | **Compilado** (se sube un binario ejecutable compilado para Linux). |
| **`runtime` en Terraform** | `python3.12` | **`provided.al2023`** (*Custom Runtime* sobre Amazon Linux 2023). |
| **`handler` en Terraform** | `main.lambda_handler` | **`bootstrap`** |
| **Contenido de `function.zip`** | `main.py` en la raíz del `.zip`. | Un único ejecutable de Linux llamado **`bootstrap`** en la raíz del `.zip`. |
| **Herramienta de empaquetado** | `Compress-Archive` sobre `src/*`. | **`cargo lambda build --release --output-format zip`** (usa `zig` para *cross-compilation* de Windows a Linux). |

## Estructura del Código en Rust (Ya creado y explicado)
- **[`Cargo.toml`](Cargo.toml)**:
  - `name = "lambda-test-rust"`
  - Dependencias clave:
    - `lambda_runtime = "0.13"`: Cliente oficial de AWS que comunica el binario `bootstrap` con la Runtime API interna de AWS Lambda.
    - `tokio = { version = "1", features = ["macros"] }`: Motor asíncrono (`async/await`) para ejecutar el ciclo de vida de la Lambda.
    - `serde` y `serde_json`: Serialización y deserialización de eventos y respuestas JSON.
- **[`src/main.rs`](src/main.rs)**:
  - `async fn function_handler(_event: LambdaEvent<Value>) -> Result<Value, Error>`: Equivalente al `lambda_handler(event, context)` de Python; une `payload` (`event`) y `context` dentro de `LambdaEvent`.
  - `#[tokio::main] async fn main()`: Punto de entrada del binario Linux que inicia `run(service_fn(function_handler)).await`.

## Troubleshooting Aprendido en Windows 11 con Rust / Cargo
1. **Error de Timeout hacia `index.crates.io:443 over proxy ...`**:
   - Ocurre cuando Cargo hereda un proxy antiguo o inactivo desde variables de entorno (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`), `~/.cargo/config.toml` o `git config --global http.proxy`.
   - Solución: Limpiar las variables de entorno / configuración de proxy para que Cargo conecte directo a `crates.io`.
2. **Error `os error 4551` (*Una directiva de Control de aplicaciones bloqueó este archivo*) en `build-script-build.exe`**:
   - **Causa**: Librerías con macros o `build.rs` (`serde`, `tokio`) compilan y ejecutan pequeños binarios `.exe` temporales para Windows dentro de `target/` durante la compilación. En Windows 11, **Smart App Control (Control inteligente de aplicaciones)** y la sincronización en tiempo real de **OneDrive** (que altera metadatos NTFS de confianza) pueden bloquear esos `.exe` recién creados sin firma digital.
   - **Solución**: Apuntar la carpeta de compilación fuera de OneDrive (`$env:CARGO_TARGET_DIR = "C:\cargo-target"`) y/o revisar la directiva de Control Inteligente de Aplicaciones en Seguridad de Windows.

## Configuración de AWS e IAM (Despliegue)
- **Account ID**: `841162666971`
- **Región principal**: `us-east-1`
- **Entorno Local**: Windows 11, PowerShell, `aws-cli/2.39.6`, Terraform instalado vía `winget`, Rust `rustc 1.99.1` / `cargo 1.99.1`, `cargo-lambda` y `zig`.
- **Usuario IAM Local (CLI Base)**: `arn:aws:iam::841162666971:user/local-devops-triny`
  - Autentica al desarrollador y tiene permiso `sts:AssumeRole` hacia el rol `devops-triny`.
- **Rol de Despliegue / DevOps**: `arn:aws:iam::841162666971:role/devops-triny`
  - Asumido automáticamente por Terraform en `providers.tf` (tanto en el bloque `backend "s3"` como en `provider "aws"`).
  - Cuenta con política de mínimo privilegio para roles `arn:aws:iam::841162666971:role/lambda-*`, `iam:PassRole` a `lambda.amazonaws.com`, `lambda:*` en `us-east-1`, y acceso al bucket de estados `triny-terraform-states-841162666971`.
  - **Nota importante a verificar en el despliegue**: Revisar en IAM si el bloque S3 de `devops-triny` tiene `arn:aws:s3:::triny-terraform-states-841162666971/lambdas/*` (comodín para todas las lambdas) o si aún estaba restringido únicamente a `lambdas/hola-mundo-py/*`.

## Estado Actual del Proyecto (Dónde nos quedamos)
### Lo que ya está completado:
1. La base de Terraform (`providers.tf`, `variables.tf`, `main.tf`, `outputs.tf`, `aws-params-dev.auto.tfvars`, `deploy.ps1`) existe en el repositorio a partir de la plantilla de Python.
2. Se verificó la instalación de Rust (`rustc`, `cargo`), `cargo-lambda` y `zig`.
3. Se crearon y explicaron [`Cargo.toml`](Cargo.toml) y [`src/main.rs`](src/main.rs) con el Hola Mundo en Rust, y se eliminó `src/main.py`.
4. Se resolvieron los bloqueos de proxy y de `os error 4551` en Windows 11, logrando compilar exitosamente el binario para Linux con `cargo lambda build --release --output-format zip`.

### Plan Paso a Paso al Reanudar la Sesión:
1. **Paso 4 (Adaptar Terraform y `deploy.ps1` para Rust)**:
   - En `variables.tf` y `aws-params-dev.auto.tfvars`: Cambiar `runtime` de `"python3.12"` a `"provided.al2023"`.
   - En `main.tf`: Cambiar `handler` de `"main.lambda_handler"` a `"bootstrap"` y actualizar la descripción.
   - En `.gitignore`: Agregar `target/` y `Cargo.lock` (opcional) de Rust.
   - En `deploy.ps1`: Reemplazar `Compress-Archive` por la compilación con `cargo lambda build --release --output-format zip` y copiar el `bootstrap.zip` generado (desde `target/lambda/$RepoName/bootstrap.zip` o `$env:CARGO_TARGET_DIR\lambda\$RepoName\bootstrap.zip`) hacia `.\function.zip` para que Terraform (`filebase64sha256("${path.module}/function.zip")`) siga funcionando igual.
2. **Paso 5 (Desplegar en AWS con `.\deploy.ps1` y actualizar `README.md`)**:
   - Ejecutar `.\deploy.ps1`, verificar permisos del bucket S3 para `lambdas/lambda-test-rust/terraform.tfstate`, aplicar los cambios en AWS, invocar la Lambda para probar la respuesta `"hola mundo desde Rust"` y documentar todo en `README.md`.
