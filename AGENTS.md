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
5. **Análisis de Infraestructura Corporativa Terraform y Pipeline CI/CD (Completado en sesión de estudio)**:
   - Se analizó paso a paso el módulo corporativo de Terraform para Lambdas en:
     `C:\Users\triny\OneDrive\Escritorio\DevSecOps\CICD\Deployment\Lambdas\cc-inf-lambda-terraform\cc-inf-lambda-terraform-master`
   - Se analizó paso a paso la Shared Library de Jenkins / Pipeline CI/CD en:
     `C:\Users\triny\OneDrive\Escritorio\DevSecOps\CICD\Deployment\Lambdas\libraries` (`deployLambda.groovy`).
   - Se creó el documento dedicado **[`DEPLOY-PF.md`](DEPLOY-PF.md)** con la guía detallada de todo el flujo de la pipeline y del módulo de Terraform clonado.
6. **Paso 4 (Adaptación de Terraform y `deploy.ps1` para Rust — Completado)**:
   - En `variables.tf` y `aws-params-dev.auto.tfvars`: Se cambió `runtime` de `"python3.12"` a `"provided.al2023"`.
   - En `main.tf`: Se cambió `handler` de `"main.lambda_handler"` a `"bootstrap"` y se actualizaron la descripción y comentarios para Rust.
   - En `deploy.ps1`: Se reemplazó `Compress-Archive` por `cargo lambda build --release --output-format zip` (usando `C:\cargo-target` por defecto si `$env:CARGO_TARGET_DIR` no está definido para evitar `os error 4551`), se copia `$env:CARGO_TARGET_DIR\lambda\$RepoName\bootstrap.zip` a `.\function.zip`, y se agregó validación de `$LASTEXITCODE` en los comandos externos.
   - En `.gitignore`: Se mantuvo `target/` ignorado y `Cargo.lock` versionado (buena práctica oficial de Rust para binarios reproducibles).
   - Se validaron `terraform fmt -check` y la sintaxis PowerShell de `deploy.ps1` sin errores.
7. **Paso 5 (Despliegue y prueba en AWS — Completado)**:
   - Se ejecutó el despliegue con `.\deploy.ps1` hacia AWS (`us-east-1`, estado remoto en S3) y se probó la invocación de la Lambda `lambda-test-rust` confirmando su funcionamiento exitoso.
8. **Pipeline en Jenkins (`Jenkinsfile` homólogo a `deploy.ps1` — Completado)**:
   - Se creó [`Jenkinsfile`](Jenkinsfile) (Declarative Pipeline para agente Linux/Docker con pasos `sh`) replicando 1 a 1 el flujo de `deploy.ps1` en modo automático (`cargo lambda build --release --output-format zip` -> `function.zip` -> `terraform init` -> `fmt`/`validate` -> `plan` -> `apply`).
   - Lee el nombre del paquete desde `Cargo.toml` para garantizar coincidencia con `target/lambda/<nombre>/bootstrap.zip` y con la ruta del `.tfstate` en S3 sin depender del nombre del Job en Jenkins.
   - Incluye `disableConcurrentBuilds()`, `-input=false`, soporte para `CARGO_TARGET_DIR` (por defecto `target`), `PATH` con `$HOME/.cargo/bin` y limpieza de `tfplan` en `post { always }`.
9. **Paso 6 — Fase 1 (Synthetic Health-Checker DevOps en Rust — Completado y validado)**:
   - Se agregaron en `Cargo.toml`: `reqwest` (con `default-features = false, features = ["rustls-tls", "json"]` para compilación cruzada sin OpenSSL), `thiserror = "2"` y features de `tokio` (`macros`, `rt-multi-thread`, `sync`, `time`).
   - Se modularizó el código con documentación didáctica en [`src/error.rs`](src/error.rs), [`src/models.rs`](src/models.rs), [`src/checker.rs`](src/checker.rs) y [`src/main.rs`](src/main.rs).
   - Se implementó concurrencia controlada (`Arc<Semaphore>` + `tokio::task::JoinSet`), reintentos con backoff, reutilización de `reqwest::Client` en *Cold Start*, clasificación `Healthy`/`Degraded`/`Down` y 6 pruebas unitarias (`cargo test`: 6 passed).
   - Se verificó la compilación cruzada a Linux con `cargo lambda build --release --output-format zip`.

---

## Resumen del Estudio: Infraestructura Corporativa (`cc-inf-lambda-terraform`) y Pipeline (`libraries`)

### 1. Módulo de Terraform (`cc-inf-lambda-terraform-master`)
- **`providers.tf`**: Define `hashicorp/aws` (`6.56.0`) y `hashicorp/random` (`3.5.0`).
- **`variables.tf`**: Variables de entrada que se llenan mediante el `.auto.tfvars` generado por el pipeline.
- **`datasources.tf` (`data` vs `resource`)**:
  - Consulta recursos que **ya existen en AWS** (creados por Redes/Seguridad):
    - `aws_vpc.default` y `aws_subnets.default` (filtrados por `tag:Name`).
    - `aws_security_group.find_by_tagName` (filtrado por `Name` y `vpc-id`).
    - `aws_iam_role.find_by_name` (si `is_create_role = false`).
    - `aws_lambda_layer_version.lambda_layers` (busca los ARNs de los layers).
    - `aws_sns_topic.this` (tópico SNS usado como Dead Letter Queue - DLQ).
    - `aws_kms_alias.this` (llave KMS para cifrar el Log Group de CloudWatch).
    - `aws_caller_identity.current`, `aws_region.aws_current_region`, `aws_partition.current`.
- **`locals.tf` (Variables internas calculadas y lógica en HCL)**:
  - Diferencia clave explicada: `variable` son datos crudos de entrada (`.tfvars`), mientras que `locals` son fórmulas internas para transformar datos antes de usarlos en `main.tf`.
  - Expresiones analizadas:
    - **Mapa fijo (`log_retention`)**: Define `14` días para ambientes bajos (`dev`, `integracion`, `qa`, `stage`) y `731` días para `prod` (consultado con `lookup()`).
    - **Interpolación de strings (`scheduler_target_role_arn`)**: Construye el ARN del rol de EventBridge Scheduler.
    - **Operador ternario `condición ? verdadero : falso` (`valid_schedule_expression`, `security_group`)**: Equivalente al `if/else` en Terraform.
    - **List Comprehension `[for ... in ... : ...]` (`layers`)**: Transforma la lista de nombres de layers en una lista de ARNs.
    - **`zipmap` + `range` (`rule_names`)**: Asigna nombres cortos (`R1`, `R2`...) a cada expresión `cron(...)` de EventBridge.
- **`main.tf` (Las 8 piezas que crea/configura)**:
  1. `backend "s3"` con plantillas `{{S3NAME}}`, `{{TFSTATE}}`, `{{AWSREGION}}` y bloqueo en DynamoDB (`ddb-lock-{{S3NAME}}`).
  2. `aws_cloudwatch_log_group.default`: Crea `/aws/lambda/${var.function_name}` con retención de días según el ambiente y cifrado KMS.
  3. `module "lambda-role"`: Módulo externo en GitLab (`cc-rsc-iam-role-terraform.git`) que crea el rol IAM de ejecución si `is_create_role = true`.
  4. `aws_lambda_function.default`: Crea la Lambda conectando VPC (`dynamic "vpc_config"`), `layers`, variables de entorno cifradas con `kms_key_arn`, X-Ray (`tracing_config = "Active"`) y DLQ (`dead_letter_config` hacia SNS).
  5. `aws_lambda_function_event_invoke_config.example`: Configura *Fail Fast* asíncrono (`maximum_retry_attempts = 0`, `maximum_event_age_in_seconds = 60`).
  6. `aws_lambda_alias.default`: Crea alias opcionales y pesos de tráfico (`routing_config`).
  7. `aws_lambda_permission.default`: Si `authorizer_lbd = true`, autoriza a `apigateway.amazonaws.com` a invocar la Lambda.
  8. `aws_scheduler_schedule.lambda_schedule` + `aws_lambda_permission.allow_scheduler`: Si `configScheduler = true`, crea reglas de horario en EventBridge Scheduler (`scheduler.amazonaws.com`) para invocar la Lambda.

### 2. Pipeline CI/CD de Despliegue (`libraries/deployLambda.groovy`)
Equivalente empresarial y automatizado de nuestro `deploy.ps1`:
1. **Asunción de Rol por Ambiente (`fullDeployment` -> `General.getCredentialsForAssumeRole` -> `Aws.assumeRole`)**:
   - Según la rama (`integration`, `qa`, `uat`, `fix`, `prod`), ejecuta `aws sts assume-role` hacia la cuenta de AWS correspondiente e inyecta `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` y `AWS_SESSION_TOKEN` con `withAWSEnv`.
2. **Validación de Parámetros (`Stage: Parameter validation` -> `General.initVars`)**:
   - Lee `aws/parameters.json` y `env.cicd.json` del repositorio de la Lambda.
   - Lee el catálogo maestro `resources/properties-lambda.json`.
   - Consulta el bucket S3 de estados en SSM (`var-pf-generic-s3terraformbackend`), valida que los parámetros SSM existan y verifica compatibilidad de `runtime` entre la Lambda y sus Layers.
3. **Calidad y Seguridad (`Semgrep`, `Sonar`, `Checkmarx`)**:
   - Ejecuta escaneos SAST en `integracion` y `qa`.
4. **Empaquetado vs Descarga (`Stage: Build` vs `Stage: Download Artifact`)**:
   - En `integracion`: `Compilacion.compilaImagen()` empaqueta el código en `lambda.zip` (con `zip` para Python o contenedor Docker para Node.js).
   - En `qa`, `uat`, `prod`: **No recompila**; `General.downloadBinary()` descarga el `.zip` certificado desde **JFrog Artifactory**.
5. **Descarga de Terraform (`Stage: Download Terraform Modules` -> `Git.cloneLbdTerraformModules` + `Parametry.setTerraformKey`)**:
   - Clona `cc-inf-lambda-terraform` y reemplaza `{{S3NAME}}`, `{{TFSTATE}}` y `{{AWSREGION}}` en `main.tf`.
6. **Construcción Dinámica de `.tfvars` (`Stage: TFVars construction` -> `Parametry.writeTfvars`)**:
   - Genera `aws/aws-params-${environment}.auto.tfvars` combinando `aws/parameters.json` + `resources/properties-lambda.json` + parámetros transversales en AWS SSM (KMS alias de logs, SNS DLQ, Kafka cluster, OpenTelemetry).
7. **Despliegue con Terraform (`Stage: Deploy` -> `Compilacion.ejecutaDeploy`)**:
   - Ejecuta `terraform init -reconfigure -upgrade` y `terraform apply -lock=false -var-file="aws/aws-params-${environmentAux}.auto.tfvars" -auto-approve`.
8. **Post-Despliegue (`Upload Artifactory`, `Confluence`, `sendDeploymentMetadata`)**:
   - Sube el artefacto versionado a Artifactory, adjunta PDFs de evidencias en Confluence e invoca una Lambda de inventario (Architecture Hub).

### 3. Significado de las 6 Propiedades en `resources/properties-lambda.json`
Agrupadas por ambiente (`integracion`, `qa`, `uat`, `fix`, `preprod`, `prod`) y por Security Group (`SG-PF-LBD-NEW`, `SG-LBD-AUTHORIZER`, `SG-LBD-SUBMITJOB`):
- **`vpc_tagName`**: Nombre (`tag:Name`) de la red privada virtual (VPC) donde vivirá la Lambda para conectarse a recursos internos.
- **`subnet_ids`**: Lista de nombres (`tag:Name`) de las subredes privadas en distintas Zonas de Disponibilidad (ej. `2a`, `2b`) para Alta Disponibilidad.
- **`profileAWS`** y **`shortcut_business_unit`**: Identificadores de la unidad de negocio (`purpose-financial` / `pf` vs `loan-management-system` / `lms`), usados para nombrar el estado `.tfstate` y etiquetar la infraestructura.
- **`policy_names_to_attach`**: Políticas IAM que se adjuntan al rol de ejecución de la Lambda (ej. `AWSLambdaBasicExecutionRole-VPC` o `AWSLambdaVPCAccessExecutionRole` para crear interfaces de red ENI en la VPC + `MW-LAMBDAS-GENERIC` para permisos comunes).
- **`kms_key_arn`**: ARN de la llave KMS administrada por la empresa (CMK) en esa cuenta de AWS para cifrar las variables de entorno de la Lambda.

---

### Plan Paso a Paso al Reanudar la Sesión:
1. **Paso 6 — Fase 2 (Traits, Webhooks y pruebas con Mocks en Rust)**:
   - Definir un `trait Notifier` (y/o `trait HttpProbe`) para aprender polimorfismo con Traits (`async` / `Box<dyn Trait>` o genéricos), enviar alertas a un webhook opcional (Discord/Slack/Telegram) leído desde variables de entorno inyectadas por Terraform (`environment { variables = ... }`).
2. **Paso 6 — Fase 3 (Mejoras de Terraform inspiradas en `cc-inf-lambda-terraform`)**:
   - Agregar `aws_cloudwatch_log_group` con `retention_in_days` + `locals.tf`, tags estándar, `EventBridge Scheduler` opcional o arquitectura `arm64`/Graviton2.
