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





