# AWS Lambda en Python - Guía Paso a Paso (Hola Mundo)

Repositorio de estudio práctico para comprender los conceptos de **AWS Lambda** con Python y su despliegue paso a paso desde la terminal usando **AWS CLI**.

---

## 1. Estructura de la Lambda

El código fuente vive en [`src/main.py`](src/main.py):

```python
import json

def lambda_handler(event, context):
    return {
        'statusCode': 200,
        'body': "hola mundo"
    }
```

### Conceptos clave:
- **`lambda_handler(event, context)`**: Es la función punto de entrada (*handler*) que AWS ejecuta cuando se invoca la Lambda.
  - **`event`**: Diccionario (`dict`) con los datos de entrada enviados a la Lambda (ej. petición de API Gateway, mensaje de SQS, JSON de prueba).
  - **`context`**: Objeto con metadatos de la ejecución (RequestId, tiempo límite restante, nombre de la función, etc.).
- **¿Hace falta `__init__.py`?**:
  - No es obligatorio para que AWS ejecute un único archivo `main.py` en la raíz del `.zip`.
  - Sin embargo, es buena práctica agregarlo (`src/__init__.py`) cuando se agregan pruebas unitarias (`pytest`) o múltiples módulos/paquetes.

---

## 2. Autenticación y Rol de Despliegue en AWS (`devops-triny`)

En lugar de darle todos los permisos directamente al usuario local de IAM, usamos el patrón de seguridad recomendado en AWS: **un usuario base que asume un Rol de Despliegue temporal (`sts:AssumeRole`)**.

- **Usuario IAM local**: `arn:aws:iam::841162666971:user/local-devops-triny`
- **Rol de Despliegue (DevOps)**: `arn:aws:iam::841162666971:role/devops-triny` *(Rol encargado de desplegar Lambdas, crear/modificar/borrar infraestructura)*.

### Paso 2.1: Configurar credenciales del usuario base
```powershell
aws configure
```
*(Se ingresan el Access Key ID y Secret Access Key del usuario `local-devops-triny`, región `us-east-1` y formato `json`).*

### Paso 2.2: Permisos necesarios en IAM para asumir el rol
Para que `local-devops-triny` pueda asumir `devops-triny`, en IAM se configuran dos partes:

1. **En el Rol (`devops-triny`) -> Trust relationships (Política de confianza)**:
   ```json
   {
       "Version": "2012-10-17",
       "Statement": [
           {
               "Effect": "Allow",
               "Principal": {
                   "AWS": "arn:aws:iam::841162666971:user/local-devops-triny"
               },
               "Action": "sts:AssumeRole"
           }
       ]
   }
   ```
2. **En el Usuario (`local-devops-triny`) -> Permissions**:
   ```json
   {
       "Version": "2012-10-17",
       "Statement": [
           {
               "Effect": "Allow",
               "Action": "sts:AssumeRole",
               "Resource": "arn:aws:iam::841162666971:role/devops-triny"
           }
       ]
   }
   ```

### Paso 2.3: Asumir el rol desde la terminal
```powershell
aws sts assume-role --role-arn arn:aws:iam::841162666971:role/devops-triny --role-session-name DespliegueTemporal --duration-seconds 900
```

Para usar las credenciales temporales devueltas en la sesión actual de PowerShell:
```powershell
$env:AWS_ACCESS_KEY_ID="TU_ASIA_ACCESS_KEY"
$env:AWS_SECRET_ACCESS_KEY="TU_SECRET_KEY"
$env:AWS_SESSION_TOKEN="TU_SESSION_TOKEN"
```

> **Tip (Perfil automático en `~/.aws/config`)**:
> Agregando este bloque en `C:\Users\triny\.aws\config`, AWS CLI asume el rol automáticamente usando `--profile devops`:
> ```ini
> [profile devops]
> role_arn = arn:aws:iam::841162666971:role/devops-triny
> source_profile = default
> ```

Verificar qué identidad está activa en la terminal:
```powershell
aws sts get-caller-identity
```

---

## 3. Empaquetado ("Compilación") de la Lambda

Python no se compila a binario; AWS Lambda recibe un **paquete de despliegue (`.zip`)**.

Para comprimir el contenido de `src/` de modo que `main.py` quede en la raíz del `.zip`:

```powershell
Compress-Archive -Path .\src\* -DestinationPath .\function.zip -Force
```

- Con `main.py` en la raíz del `.zip`, el **Handler** en AWS se configura como: `main.lambda_handler` (`nombre_archivo.nombre_funcion`).

---

## 4. Instalación y Conexión de Terraform con AWS

### Paso 4.1: Instalar Terraform en Windows
Usando Winget en PowerShell:
```powershell
winget install Hashicorp.Terraform
```
*(Reiniciar la terminal después de instalar y verificar con `terraform -version`).*

### Paso 4.2: ¿Cómo se conecta Terraform a AWS?
1. **En tu PC (Credenciales)**: No hace falta ejecutar ningún comando extra de login en Terraform. Terraform lee automáticamente las credenciales que ya configuraste con `aws configure` (`local-devops-triny`).
2. **Asunción automática del rol `devops-triny`**: En la configuración del proveedor de AWS en Terraform (`provider "aws"`), se agrega el bloque `assume_role` para que Terraform asuma el rol `devops-triny` automáticamente en cada despliegue:
   ```hcl
   provider "aws" {
     region = "us-east-1"

     assume_role {
       role_arn     = "arn:aws:iam::841162666971:role/devops-triny"
       session_name = "TerraformDeploySession"
     }
   }
   ```
3. **En la consola de AWS (Permisos del rol `devops-triny`)**:
   El rol `devops-triny` debe tener adjuntos en IAM los permisos para crear los recursos que Terraform vaya a gestionar (por ejemplo, permisos de **Lambda**, **IAM** para crear el rol de ejecución de la Lambda, y **CloudWatch Logs**, o `AdministratorAccess` en caso de ser un rol maestro de infraestructura).

---

## 5. ¿Qué infraestructura necesita una Lambda en AWS?

Para que una función Lambda exista y funcione correctamente en AWS, se necesitan **4 piezas fundamentales** (que crearemos con Terraform):

1. **Paquete de código (`.zip`) — `data "archive_file"`**:
   - Comprime automáticamente el código de `src/main.py` en un archivo `.zip` y calcula su hash (para que Terraform detecte cambios en el código y actualice la Lambda).
2. **Rol de Ejecución de la Lambda (*Execution Role*) — `aws_iam_role`**:
   - **Obligatorio en AWS**: Toda Lambda necesita su propia identidad en IAM cuya entidad de confianza (*Trust Policy*) sea el servicio `lambda.amazonaws.com`.
3. **Permisos de Logs (CloudWatch) — `aws_iam_role_policy_attachment`**:
   - Se le adjunta al rol de ejecución la política administrada por AWS `AWSLambdaBasicExecutionRole`. Esto permite que la Lambda escriba sus `print()` y errores en **Amazon CloudWatch Logs**.
4. **El Recurso de la Función Lambda — `aws_lambda_function`**:
   - Une todo lo anterior y define el nombre de la función, el entorno de ejecución (*runtime*, ej. `python3.12`), el *handler* (`main.lambda_handler`) y el rol asignado.

---

## 6. Archivos de Terraform en el Repositorio

Terraform lee automáticamente **todos los archivos terminados en `.tf`** en la raíz y los combina como si fueran uno solo. Se dividen por orden y claridad:

- **[`providers.tf`](providers.tf)**: Define el plugin necesario (`hashicorp/aws`), el backend S3 y configura la conexión a AWS en `us-east-1` asumiendo automáticamente el rol `devops-triny`.
- **[`variables.tf`](variables.tf)**: Declara las variables de entrada de Terraform (como `lambda_name`, que recibe automáticamente el nombre del repositorio desde `deploy.ps1`).
- **[`main.tf`](main.tf)**: Contiene los bloques `resource` que construyen el rol de ejecución (`lambda-<lambda_name>-exec-role`), el permiso de CloudWatch Logs y la función Lambda (`<lambda_name>`).
- **[`outputs.tf`](outputs.tf)**: Muestra en pantalla al finalizar el despliegue el nombre y los ARNs de los recursos creados.

### Comandos del flujo de trabajo en Terraform:
1. **`terraform init`**: Descarga los plugins (`aws` y `archive`) en la carpeta oculta `.terraform/`. Solo se ejecuta la primera vez o cuando se agregan nuevos providers.
2. **`terraform plan`**: Simula qué va a hacer Terraform en AWS comparando tu código `.tf` contra tu cuenta de AWS, sin crear nada todavía.
3. **`terraform apply`**: Muestra el plan, pide confirmación (`yes`) y crea/actualiza la infraestructura en AWS.
4. **`terraform destroy`**: Elimina de AWS todos los recursos creados por este proyecto para no dejar nada encendido.

---

## 7. Permisos de Mínimo Privilegio para el Rol `devops-triny`

Para que el rol `devops-triny` pueda desplegar con Terraform siguiendo el **Principio de Mínimo Privilegio (Least Privilege)**, se creó una política en línea (*Inline Policy*) en IAM con 3 bloques específicos:

1. **`GestionarRolesDeEjecucionLambda`**: Permite crear, leer, actualizar, adjuntar políticas y eliminar únicamente roles cuyo nombre empiece por `lambda-*` (`arn:aws:iam::841162666971:role/lambda-*`).
2. **`PasarRolAServicioLambda` (`iam:PassRole`)**: Permite entregarle el rol de ejecución exclusivamente al servicio `lambda.amazonaws.com`.
3. **`GestionarFuncionesLambda`**: Permite crear, leer, actualizar, invocar y eliminar funciones Lambda en `us-east-1` (`arn:aws:lambda:us-east-1:841162666971:function:*`).

```json
{
	"Version": "2012-10-17",
	"Statement": [
		{
			"Sid": "GestionarRolesDeEjecucionLambda",
			"Effect": "Allow",
			"Action": [
				"iam:CreateRole",
				"iam:GetRole",
				"iam:DeleteRole",
				"iam:UpdateRole",
				"iam:UpdateAssumeRolePolicy",
				"iam:TagRole",
				"iam:UntagRole",
				"iam:ListRoleTags",
				"iam:AttachRolePolicy",
				"iam:DetachRolePolicy",
				"iam:ListAttachedRolePolicies",
				"iam:ListRolePolicies",
				"iam:ListInstanceProfilesForRole"
			],
			"Resource": "arn:aws:iam::841162666971:role/lambda-*"
		},
		{
			"Sid": "PasarRolAServicioLambda",
			"Effect": "Allow",
			"Action": "iam:PassRole",
			"Resource": "arn:aws:iam::841162666971:role/lambda-*",
			"Condition": {
				"StringEquals": {
					"iam:PassedToService": "lambda.amazonaws.com"
				}
			}
		},
		{
			"Sid": "GestionarFuncionesLambda",
			"Effect": "Allow",
			"Action": [
				"lambda:CreateFunction",
				"lambda:GetFunction",
				"lambda:GetFunctionConfiguration",
				"lambda:GetFunctionCodeSigningConfig",
				"lambda:ListVersionsByFunction",
				"lambda:UpdateFunctionCode",
				"lambda:UpdateFunctionConfiguration",
				"lambda:DeleteFunction",
				"lambda:InvokeFunction",
				"lambda:ListTags",
				"lambda:TagResource",
				"lambda:UntagResource"
			],
			"Resource": "arn:aws:lambda:us-east-1:841162666971:function:*"
		}
	]
}
```

---

## 8. Script Automatizado y Dinámico de Despliegue (`deploy.ps1`)

El archivo [`deploy.ps1`](deploy.ps1) está diseñado como una **plantilla reutilizable** para cualquier repositorio de Lambda en Python combinando archivos `.auto.tfvars` por ambiente y el nombre dinámico del repositorio:

1. **Archivo de parámetros por ambiente ([`aws-params-dev.auto.tfvars`](aws-params-dev.auto.tfvars))**:
   - Contiene las configuraciones propias del ambiente (`environment`, `runtime`, `timeout`, `memory_size`) y se pasa con `-var-file="aws-params-$environmentAux.auto.tfvars"`.
2. **Detecta dinámicamente el nombre del repositorio**:
   - Usa `$RepoName = Split-Path -Leaf (Get-Location)` (ej. `lambda-test-py`) y lo pasa explícitamente con `-var="lambda_name=$RepoName"`.
   - Nombra automáticamente la función Lambda como `<NOMBRE_REPO>` y su rol IAM como `lambda-<NOMBRE_REPO>-exec-role`.
3. **Asigna dinámicamente la ruta del estado en S3 (`key`)**:
   - Ejecuta `terraform init -reconfigure -backend-config="key=lambdas/$RepoName/terraform.tfstate"`, asegurando que cada repositorio guarde su estado en su propia carpeta dentro del bucket S3 sin pisar a otros proyectos.
4. **Empaqueta, valida, planifica y despliega**:
   - Comprime `src/*` en `function.zip` (`Compress-Archive`), valida la sintaxis y ejecuta:
     ```powershell
     terraform plan -var-file="aws-params-$environmentAux.auto.tfvars" -var="lambda_name=$RepoName" -out=tfplan
     ```
   - Solicita confirmación manual (`si`) antes de `terraform apply "tfplan"`.

Para ejecutarlo desde PowerShell:
```powershell
.\deploy.ps1
```

---

## 9. Estado de Terraform (`terraform.tfstate`) y Backend Remoto en S3

### ¿Qué es el Estado de Terraform?
El archivo `terraform.tfstate` es la **"memoria" o inventario oficial** de Terraform. Conecta lo que está escrito en tu código (`.tf`) con los recursos reales creados en AWS (ARNs, hashes SHA256, configuraciones).
- En cada despliegue, Terraform compara **3 elementos**: tu código (`main.tf`), su memoria (`terraform.tfstate`) y la cuenta real de AWS.
- Nunca debe editarse manualmente ni subirse a Git (por eso está en `.gitignore`).

### Configuración de Backend Remoto en S3 (`providers.tf`)
Para que el estado no dependa únicamente del disco duro local (o para cuando se usan agentes efímeros en pipelines CI/CD), en [`providers.tf`](providers.tf) se configuró el bloque `backend "s3"` dentro de `terraform { ... }`:

```hcl
  backend "s3" {
    bucket       = "triny-terraform-states-841162666971"     # Tu bucket en S3
    key          = "lambdas/hola-mundo-py/terraform.tfstate" # Ruta exclusiva para este proyecto
    region       = "us-east-1"
    encrypt      = true # Cifra el estado en S3
    use_lockfile = true # Bloqueo nativo en S3 (Terraform 1.10+)
    assume_role = {
      role_arn = "arn:aws:iam::841162666971:role/devops-triny"
    }
  }
```

#### Requisitos en AWS para que funcione el Backend S3:
1. **Crear el bucket S3** `triny-terraform-states-841162666971` en `us-east-1` (recomendado activar *Bucket Versioning*).
2. **Agregar el bloque de permisos S3** a la política de mínimo privilegio del rol `devops-triny`:
   ```json
   {
   	"Sid": "GuardarEstadoTerraformEnS3",
   	"Effect": "Allow",
   	"Action": [
   		"s3:ListBucket",
   		"s3:GetObject",
   		"s3:PutObject",
   		"s3:DeleteObject"
   	],
   	"Resource": [
   		"arn:aws:s3:::triny-terraform-states-841162666971",
   		"arn:aws:s3:::triny-terraform-states-841162666971/lambdas/hola-mundo-py/*"
   	]
   }
   ```
3. Al volver a ejecutar `.\deploy.ps1` (o `terraform init -migrate-state`), Terraform detecta el cambio de backend y pregunta si deseas copiar (`yes`) el `terraform.tfstate` local hacia el bucket S3.

---

## 10. AWS Lambda en Rust vs Python (Evolución de este Repositorio)

Al pasar de Python a **Rust**, la infraestructura base de AWS (Rol IAM, permisos de CloudWatch, Backend S3) es **idéntica**, pero cambia la forma en que se empaqueta y ejecuta el código:

| Característica | AWS Lambda en Python | AWS Lambda en Rust |
| :--- | :--- | :--- |
| **Tipo de lenguaje** | Interpretado (se sube `.py`). | **Compilado** (se sube un binario ejecutable compilado para Linux). |
| **`runtime` en Terraform** | `python3.12` | **`provided.al2023`** (*Custom Runtime* sobre Amazon Linux 2023). |
| **`handler` en Terraform** | `main.lambda_handler` | **`bootstrap`** |
| **Contenido de `function.zip`** | `main.py` en la raíz del `.zip`. | Un único ejecutable de Linux llamado **`bootstrap`** en la raíz del `.zip`. |
| **Herramienta de empaquetado** | `Compress-Archive` sobre `src/*`. | **`cargo lambda build --release --output-format zip`** (usa `zig` para *cross-compilation* de Windows a Linux). |

### Archivos de Rust en el proyecto:
- **[`Cargo.toml`](Cargo.toml)**: Define el proyecto y las dependencias `lambda_runtime`, `tokio` y `serde_json`.
- **[`src/main.rs`](src/main.rs)**: Define `async fn function_handler(_event: LambdaEvent<Value>) -> Result<Value, Error>` y la función principal `#[tokio::main] async fn main()`.

> **Tip en Windows 11 (Smart App Control + OneDrive)**:
> Si aparece el bloqueo `os error 4551` al compilar scripts temporales de Rust (`build-script-build.exe`) dentro de una carpeta sincronizada con OneDrive, redirigir la carpeta `target` fuera de OneDrive antes de compilar:
> ```powershell
> $env:CARGO_TARGET_DIR = "C:\cargo-target"
> cargo lambda build --release --output-format zip
> ```

### Adaptación de Terraform y `deploy.ps1` para Rust (Paso 4)
Para que nuestra plantilla original de Python funcione con el binario compilado de Rust sin cambiar la infraestructura base (IAM Role, CloudWatch Logs, Backend S3), se aplicaron 4 ajustes clave:

1. **[`variables.tf`](variables.tf) y [`aws-params-dev.auto.tfvars`](aws-params-dev.auto.tfvars) (`runtime = "provided.al2023"`)**:
   - AWS Lambda no ofrece un runtime administrado llamado `"rust"`. En su lugar, los lenguajes compilados utilizan un **Custom Runtime** sobre Amazon Linux 2023 (`provided.al2023`), donde el propio binario (vía `lambda_runtime`) se comunica con la Runtime API de AWS.
2. **[`main.tf`](main.tf) (`handler = "bootstrap"` y descripción)**:
   - Con `provided.al2023`, AWS Lambda ignora los nombres de módulo como `main.lambda_handler` y busca directamente un archivo ejecutable de Linux llamado **`bootstrap`** en la raíz del `.zip`.
   - `filename` y `source_code_hash` siguen apuntando a `${path.module}/function.zip`: así Terraform detecta automáticamente cualquier cambio en `src/main.rs` en cuanto se genera un nuevo `.zip`.
3. **[`deploy.ps1`](deploy.ps1) (Compilación cruzada con `cargo-lambda` y control de errores)**:
   - Reemplaza `Compress-Archive` por `cargo lambda build --release --output-format zip`, que compila el código Rust para Linux (`x86_64`) usando `zig` y genera `bootstrap.zip`.
   - Define automáticamente `$env:CARGO_TARGET_DIR = "C:\cargo-target"` (si no estaba definido) para evitar el bloqueo `os error 4551` de Windows 11 + OneDrive.
   - Copia `$env:CARGO_TARGET_DIR\lambda\$RepoName\bootstrap.zip` hacia `.\function.zip` manteniendo el mismo contrato que espera Terraform.
   - Verifica `$LASTEXITCODE` después de `cargo lambda build` y de los comandos de `terraform` para detener el script inmediatamente si un comando externo falla.
4. **[`.gitignore`](.gitignore) (`target/` ignorado, `Cargo.lock` versionado)**:
   - `target/` se ignora porque contiene artefactos pesados de compilación.
   - `Cargo.lock` **sí se conserva en Git** (buena práctica oficial de Rust para binarios/aplicaciones) para garantizar compilaciones reproducibles con las mismas versiones exactas de dependencias.

### Despliegue y prueba en AWS (Paso 5)
Una vez adaptado Terraform y `deploy.ps1`, el despliegue y verificación se ejecutan así:
```powershell
.\deploy.ps1
```
Y para invocar la función desde AWS CLI (con el perfil que asume `devops-triny`):
```powershell
aws lambda invoke --function-name lambda-test-rust --payload '{}' response.json --profile devops
Get-Content response.json
```
*(Resultado verificado exitosamente en AWS: `{"body":"hola mundo desde Rust","statusCode":200}`).*

### Automatización en Jenkins ([`Jenkinsfile`](Jenkinsfile))
Para ejecutar el mismo flujo de [`deploy.ps1`](deploy.ps1) desde un **Jenkins corriendo en Linux / contenedor Docker**, se creó el archivo declarativo [`Jenkinsfile`](Jenkinsfile) con stages equivalentes 1 a 1:

| Paso en `deploy.ps1` (Windows) | Stage homólogo en `Jenkinsfile` (Linux/Docker) | Diferencia clave en CI/CD |
| :--- | :--- | :--- |
| `$RepoName = Split-Path -Leaf (Get-Location)` | `Preparar variables` | Lee `name` desde [`Cargo.toml`](Cargo.toml) porque en Jenkins la carpeta del workspace toma el nombre del Job y no necesariamente del repositorio. Así comparte el mismo estado en S3 (`lambdas/lambda-test-rust/terraform.tfstate`). |
| `$env:CARGO_TARGET_DIR = "C:\cargo-target"` + `cargo lambda build` | `0. Compilar y empaquetar Rust (cargo-lambda)` | En Linux/Docker usa `${CARGO_TARGET_DIR:-target}` y agrega `$HOME/.cargo/bin` al `PATH`. Copia `bootstrap.zip` a `./function.zip`. |
| `terraform -version` | `1. Verificar Terraform` | Verifica la versión instalada en el contenedor/agente. |
| `terraform init -reconfigure -backend-config=...` | `2. Inicializar Terraform (Backend S3)` | Agrega `-input=false` para evitar bloqueos interactivos en CI. |
| `terraform fmt` + `terraform validate` | `3. Validar sintaxis de archivos .tf` | Valida formato y sintaxis antes de planificar. |
| `terraform plan ... -out=tfplan` | `4. Generar plan de despliegue (terraform plan)` | Valida que exista `aws-params-${ENV_AUX}.auto.tfvars` y genera `tfplan`. |
| `Read-Host` + `terraform apply "tfplan"` | `5. Desplegar en AWS (terraform apply)` | Aplica automáticamente `tfplan` sin pausa interactiva (`-input=false`) y usa `disableConcurrentBuilds()` para proteger el lock del estado. |
| `Remove-Item "tfplan"` | `post { always { sh 'rm -f tfplan' } }` | Limpia `tfplan` siempre, incluso si el build falla. |

### Proyecto Práctico de Rust: Synthetic Health-Checker Concurrente (Paso 6 — Fase 1)
La Lambda evolucionó de un "Hola Mundo" a un **Monitor Sintético de Endpoints (DevOps Health-Checker)** dividido en 4 módulos con documentación didáctica dentro del código:

| Archivo | Responsabilidad | Conceptos clave de Rust aplicados |
| :--- | :--- | :--- |
| [`Cargo.toml`](Cargo.toml) | Dependencias (`reqwest` con `rustls-tls`, `tokio`, `thiserror`, `serde`) | Por qué usar `rustls-tls` en vez de OpenSSL para *cross-compilation* limpia con `cargo-lambda` + `zig`. |
| [`src/error.rs`](src/error.rs) | Errores de validación e inicialización (`HealthCheckError`) | `Result<T, E>` en vez de excepciones, `thiserror` (`#[derive(Error)]`, `#[from]`) y operador `?`. |
| [`src/models.rs`](src/models.rs) | Contratos JSON y agregación (`CheckRequest`, `TargetConfig`, `HealthStatus`, `HealthReport`) | `struct`, `enum` con datos (*Tagged Enum* en `serde`), `Option<T>`, valores por defecto (`#[serde(default)]`), `match` exhaustivo, `&self` (*borrowing*) vs transferencia de propiedad (*ownership*). |
| [`src/checker.rs`](src/checker.rs) | Motor HTTP paralelo, reintentos con backoff y tests | Funciones puras con `&str`, `if let Some(...)`, concurrencia con `Arc<Semaphore>` + `tokio::task::JoinSet`, RAII (`Drop` del permiso del semáforo), iteradores (`.into_iter().map().collect()`) y pruebas unitarias (`#[cfg(test)]`). |
| [`src/main.rs`](src/main.rs) | Arranque de la Lambda y handler | Organización con `mod`, reutilización de `reqwest::Client` en el *Cold Start* (prestado con `&client` en *Warm Starts*) y closures `move`. |

#### Ejecutar pruebas unitarias en local:
```powershell
$env:CARGO_TARGET_DIR = "C:\cargo-target"
cargo test
```

#### Payload JSON de ejemplo para probar en AWS Lambda:
```json
{
  "max_concurrency": 3,
  "targets": [
    {
      "name": "rick-and-morty-rick",
      "url": "https://rickandmortyapi.com/api/character/1",
      "expected_status": 200,
      "max_latency_ms": 1500,
      "expected_body_contains": "Rick Sanchez"
    },
    {
      "name": "github-terraform-release",
      "url": "https://api.github.com/repos/hashicorp/terraform/releases/latest",
      "expected_status": 200,
      "max_latency_ms": 2000
    },
    {
      "name": "simular-latencia-degraded",
      "url": "https://httpbin.org/delay/2",
      "expected_status": 200,
      "timeout_ms": 5000,
      "max_latency_ms": 800
    },
    {
      "name": "simular-error-down",
      "url": "https://rickandmortyapi.com/api/character/999999",
      "expected_status": 200,
      "retries": 1
    }
  ]
}
```
*(Nota: Si pruebas endpoints lentos o con reintentos, recuerda que `timeout` en `aws-params-dev.auto.tfvars` es `10` segundos; puedes subirlo si agregas muchos endpoints).*

---

## 11. Estudio de Caso Real: Módulo de Terraform Corporativo (`cc-inf-lambda-terraform`)

Para comprender cómo escala nuestro Terraform básico hacia un entorno empresarial (bancario/financiero), analizamos el módulo corporativo `cc-inf-lambda-terraform`.

### 11.1 Organización en 6 archivos `.tf`
| Archivo | Propósito |
| :--- | :--- |
| `providers.tf` | Descarga los plugins `hashicorp/aws` y `hashicorp/random`. |
| `variables.tf` | Define todas las variables de entrada que llenará el archivo `.auto.tfvars`. |
| `datasources.tf` | **Solo lectura (`data`)**: Consulta recursos que **ya existen** en AWS (creados previamente por los equipos de Redes o Seguridad). |
| `locals.tf` | **Variables internas calculadas (`locals`)**: Transforma datos y aplica fórmulas para mantener limpio `main.tf`. |
| `main.tf` | **Creación (`resource` y `module`)**: Define los recursos reales que Terraform creará o modificará en AWS. |
| `outputs.tf` | Devuelve el nombre y ARN de la función Lambda creada. |

---

### 11.2 ¿Qué es `datasources.tf` (`data` vs `resource`)?
Mientras que `resource` **crea** un objeto nuevo en AWS, **`data` solo busca y lee** un objeto que ya existe en la cuenta de AWS para obtener su ID o ARN:
- **`data "aws_vpc" "default"`** y **`data "aws_subnets" "default"`**: Buscan la red privada (VPC) y las subredes filtrando por su etiqueta `tag:Name`.
- **`data "aws_security_group" "find_by_tagName"`**: Busca los *Security Groups* por etiqueta `Name` dentro de esa VPC.
- **`data "aws_iam_role" "find_by_name"`**: Busca un rol IAM existente cuando `is_create_role = false`.
- **`data "aws_lambda_layer_version" "lambda_layers"`**: Busca las versiones más recientes de cada *Lambda Layer* por nombre.
- **`data "aws_sns_topic" "this"`**: Busca el tópico SNS que recibirá los errores de la Lambda (*Dead Letter Queue - DLQ*).
- **`data "aws_kms_alias" "this"`**: Busca la llave criptográfica KMS para cifrar los logs en CloudWatch.
- **`data "aws_caller_identity"`** y **`data "aws_region"`**: Obtienen el Account ID y la región actual de AWS.

---

### 11.3 ¿Qué son los `locals` (`locals.tf`) y por qué tienen lógica de programación?
- **`variable` (`var.x`)**: Son datos crudos de entrada escritos en `.tfvars`. No permiten fórmulas.
- **`locals` (`local.x`)**: Son como **celdas con fórmulas en Excel**. Toman las variables sencillas que escribió el desarrollador y las convierten en estructuras o ARNs complejos que exige AWS.

#### Las 5 estructuras lógicas clave en `locals.tf`:
1. **Diccionario / Tabla de búsqueda (`log_retention`)**:
   ```hcl
   log_retention = {
     dev         = 14
     integracion = 14
     qa          = 14
     stage       = 14
     prod        = 731
   }
   ```
   En `main.tf` se usa `lookup(local.log_retention, var.environment, 14)` para asignar automáticamente **14 días** de retención de logs en ambientes bajos y **731 días (2 años)** en producción.
2. **Interpolación de textos (`scheduler_target_role_arn`)**:
   Une variables dentro de un string con `${...}` (equivalente a un `f-string` en Python) para armar el ARN completo de un rol IAM.
3. **Operador Ternario `CONDICIÓN ? SI_VERDADERO : SI_FALSO` (`valid_schedule_expression`)**:
   Es el `if / else` de Terraform:
   ```hcl
   valid_schedule_expression = var.schedule_expression != null ? var.schedule_expression : []
   ```
   Si `var.schedule_expression` tiene datos, los usa; si viene `null`, devuelve una lista vacía `[]`.
4. **Ciclo `for` / Comprensión de listas (`layers`)**:
   ```hcl
   layers = [for name in var.layer_names : data.aws_lambda_layer_version.lambda_layers[name].arn]
   ```
   Recorre cada nombre de layer y extrae su `.arn` consultado en `datasources.tf`.
5. **`zipmap` + `range` (`rule_names`)**:
   Toma una lista de expresiones cron (ej. `["cron(0 8 * * ? *)", "cron(0 20 * * ? *)"]`) y las empareja con códigos cortos (`["R1", "R2"]`) para nombrar las reglas en AWS (`SCHED-MI_LAMBDA-R1`, `SCHED-MI_LAMBDA-R2`).

---

### 11.4 Las 8 piezas de infraestructura que crea `main.tf`
1. **`backend "s3"`**: Guarda el estado `.tfstate` en S3 usando plantillas `{{S3NAME}}`, `{{TFSTATE}}` y `{{AWSREGION}}` que el pipeline reemplaza antes de iniciar.
2. **`aws_cloudwatch_log_group.default`**: Crea la carpeta de logs `/aws/lambda/<function_name>` con retención automática de días (`14` o `731`) y encriptación KMS.
3. **`module "lambda-role"`**: Llama a un módulo de GitLab para crear el Rol IAM de la Lambda si `var.is_create_role == true`.
4. **`aws_lambda_function.default`**: Crea la Lambda configurando:
   - Conexión a red privada corporativa (`dynamic "vpc_config"` con Subnets y Security Groups).
   - Librerías compartidas (`layers`).
   - Variables de entorno (`environment`) cifradas con llave KMS (`kms_key_arn`).
   - Trazabilidad activa en AWS X-Ray (`tracing_config { mode = "Active" }`).
   - Buzón de fallos asíncronos (`dead_letter_config` apuntando a SNS).
5. **`aws_lambda_function_event_invoke_config`**: Configura estrategia *Fail Fast* para invocaciones asíncronas (`maximum_retry_attempts = 0` y `maximum_event_age_in_seconds = 60`).
6. **`aws_lambda_alias.default`**: Crea alias de versiones (ej. `LIVE`) y permite distribuir tráfico porcentual (`routing_config`).
7. **`aws_lambda_permission.default`**: Si `authorizer_lbd = true`, otorga permiso a **API Gateway** (`apigateway.amazonaws.com`) para invocar la Lambda como *Authorizer*.
8. **`aws_scheduler_schedule` + `aws_lambda_permission.allow_scheduler`**: Si `configScheduler = true`, crea tareas programadas por horario en **Amazon EventBridge Scheduler** (`scheduler.amazonaws.com`) y les da permiso de invocar la Lambda.

---

## 12. Estudio de Caso Real: Pipeline CI/CD de Despliegue (`deployLambda.groovy`)

La librería de Jenkins (`libraries/deployLambda.groovy`) es la versión automatizada y multi-ambiente de nuestro script local [`deploy.ps1`](deploy.ps1).

### 12.1 ¿Cómo funciona el flujo de principio a fin?
En el repositorio de cada Lambda, el desarrollador **no guarda archivos `.tf` ni `.tfvars`**; únicamente guarda su código fuente, `aws/parameters.json` y `env.cicd.json`. La pipeline ejecuta estos pasos:

1. **Asunción de Rol IAM por Ambiente (`fullDeployment` $\rightarrow$ `getCredentialsForAssumeRole`)**:
   - Según la rama de Git (`integration`, `qa`, `uat`, `fix`, `prod`), ejecuta `aws sts assume-role` hacia la cuenta de AWS de ese ambiente e inyecta las credenciales temporales en el entorno (`withAWSEnv`).
2. **Validación de Parámetros (`Stage: Parameter validation` $\rightarrow$ `General.initVars`)**:
   - Lee `aws/parameters.json` (configuración básica de la Lambda) y `env.cicd.json` (parámetros SSM y secretos requeridos).
   - Lee el catálogo maestro `resources/properties-lambda.json`.
   - Verifica en AWS que los parámetros de SSM existan y que el `runtime` de los *Lambda Layers* coincida con el `runtime` de la Lambda.
3. **Escaneos de Calidad y Seguridad (`Semgrep`, `Sonar`, `Checkmarx`)**:
   - En `integracion` y `qa` analiza el código estáticamente en busca de vulnerabilidades y *code smells*.
4. **Empaquetado vs Descarga (`Stage: Build` vs `Stage: Download Artifact`)**:
   - **En `integracion` (`Compilacion.compilaImagen`)**: Empaqueta el código en **`lambda.zip`** (usando `zip` directo para Python o compilando dentro de un contenedor Docker para Node.js).
   - **En `qa`, `uat`, `prod` (`General.downloadBinary`)**: **No vuelve a compilar**. Descarga desde **JFrog Artifactory** exactamente el mismo `lambda.zip` que fue probado en el ambiente anterior (*Build Once, Deploy Many*).
5. **Descarga del Módulo de Terraform (`Stage: Download Terraform Modules`)**:
   - Clona el repositorio `cc-inf-lambda-terraform`, copia todos los `*.tf` al workspace y reemplaza en `main.tf` los comodines `{{S3NAME}}`, `{{TFSTATE}}` y `{{AWSREGION}}`.
6. **Construcción Automática del `.auto.tfvars` (`Stage: TFVars construction` $\rightarrow$ `Parametry.writeTfvars`)**:
   - Genera dinámicamente el archivo `aws/aws-params-${environment}.auto.tfvars` combinando:
     - Lo que definió el desarrollador en `aws/parameters.json`.
     - Los datos de red y seguridad del ambiente en `resources/properties-lambda.json`.
     - Parámetros transversales consultados en vivo desde AWS SSM Parameter Store (alias KMS de logs, tópico SNS para DLQ, ARN de Kafka, variables de OpenTelemetry).
7. **Despliegue con Terraform (`Stage: Deploy` $\rightarrow$ `Compilacion.ejecutaDeploy`)**:
   - Ejecuta `terraform init -reconfigure -upgrade` y `terraform apply -lock=false -var-file="aws/aws-params-${environmentAux}.auto.tfvars" -auto-approve`.
   - Notifica el resultado por **Telegram**.
8. **Post-Despliegue (`Upload Artifactory`, `Confluence`, `sendDeploymentMetadata`)**:
   - Calcula la nueva versión semántica (`0.0.1` $\rightarrow$ `0.0.2`), sube el `.zip` a Artifactory, publica los reportes PDF en Confluence y envía metadatos del despliegue al inventario central (*Architecture Hub*).

---

### 12.2 ¿Qué significan las 6 propiedades de `resources/properties-lambda.json`?
En `properties-lambda.json`, cada ambiente (`integracion`, `qa`, `uat`, `fix`, `preprod`, `prod`) agrupa configuraciones por Security Group (ej. `SG-PF-LBD-NEW`):

```json
"SG-PF-LBD-NEW": {
    "vpc_tagName": "VPC-PF-MIDDLE-DEV",
    "subnet_ids": ["subnet-pf-middle-nrt-private-2a", "subnet-pf-middle-nrt-private-2b"],
    "profileAWS": "purpose-financial",
    "shortcut_business_unit": "pf",
    "policy_names_to_attach": ["MW-LAMBDAS-GENERIC","AWSLambdaBasicExecutionRole-VPC"],
    "kms_key_arn": "arn:aws:kms:us-east-1:640168454034:key/831c2d72-c044-4ef0-81cd-5aba2468ea79"
}
```

1. **`vpc_tagName`**: Nombre (`tag:Name`) de la **red privada virtual (VPC)** donde se colocará la Lambda para que pueda comunicarse con bases de datos y servicios internos que no están en internet.
2. **`subnet_ids`**: Nombres (`tag:Name`) de las **subredes privadas** dentro de la VPC. Se eligen al menos 2 en distintas Zonas de Disponibilidad (`2a` y `2b`) para garantizar **Alta Disponibilidad** si un centro de datos falla.
3. **`profileAWS`** y 4. **`shortcut_business_unit`**: Identifican la **unidad de negocio** (`purpose-financial` / `pf` vs `loan-management-system` / `lms`). Se utilizan para armar el nombre único del archivo `.tfstate` en S3 y etiquetar recursos.
5. **`policy_names_to_attach`**: Lista de **políticas IAM** que se adjuntarán al Rol de Ejecución de la Lambda:
   - `AWSLambdaBasicExecutionRole-VPC` (o `AWSLambdaVPCAccessExecutionRole`): Permite a la Lambda escribir logs en CloudWatch y crear tarjetas de red virtuales (ENI) para conectarse a las subredes de la VPC.
   - `MW-LAMBDAS-GENERIC`: Política corporativa con permisos comunes para las Lambdas de Middleware.
6. **`kms_key_arn`**: ARN de la **llave criptográfica en AWS KMS** propia de la empresa (CMK) usada para cifrar de forma segura las variables de entorno (`lambda_environment.variables`) de la función Lambda.






