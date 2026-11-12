# Guía Completa: Pipeline CI/CD de Lambdas (`deployLambda.groovy`) y Módulo de Terraform (`cc-inf-lambda-terraform`)

Este documento detalla paso a paso cómo funciona el flujo empresarial de despliegue de funciones **AWS Lambda** en Jenkins (`libraries/deployLambda.groovy`) y cómo se conecta con el módulo de infraestructura de **Terraform** que clona durante la ejecución (`cc-inf-lambda-terraform`).

---

## 1. Panorama General: ¿Cómo se conectan el Repositorio, la Pipeline y Terraform?

En este modelo corporativo, **el repositorio de cada Lambda NO contiene archivos `.tf` ni `.tfvars`**. La separación de responsabilidades es la siguiente:

1. **Repositorio de la Lambda (Desarrollador)**:
   - Código fuente (`.py` para Python o `src/` + `package.json` para Node.js).
   - **`aws/parameters.json`**: Configuración básica de la Lambda (`function_name`, `handler`, `runtime`, `memory_size`, `timeout`, `lambda_layers`, `vpc_config.security_group_name`, `configScheduler`, `schedule_expression`).
   - **`env.cicd.json`**: Nombres de los parámetros en AWS SSM Parameter Store (`Parameters`) y secretos en AWS Secrets Manager (`Secrets`) que requiere la función.
2. **Repositorio de la Pipeline (`libraries` - Jenkins Shared Library)**:
   - Orquesta todo el ciclo desde `deployLambda.groovy`.
   - Tiene el catálogo maestro **`resources/properties-lambda.json`** con los datos de red (VPC, Subnets), políticas IAM y llaves KMS de cada ambiente (`integracion`, `qa`, `uat`, `fix`, `preprod`, `prod`).
   - **Fabrica al vuelo** el archivo `aws/aws-params-${environment}.auto.tfvars`.
3. **Repositorio de Terraform (`cc-inf-lambda-terraform`)**:
   - Es clonado dinámicamente por la pipeline dentro del workspace de Jenkins.
   - Contiene los 6 archivos `.tf` (`providers.tf`, `variables.tf`, `datasources.tf`, `locals.tf`, `main.tf`, `outputs.tf`) que crean y configuran la infraestructura en AWS.

```mermaid
flowchart TD
    subgraph RepoDev["1. Repo de la Lambda"]
        Code["Código (.py / Node.js)"]
        ParamsJson["aws/parameters.json"]
        EnvCicd["env.cicd.json"]
    end

    subgraph Pipeline["2. Pipeline CI/CD (deployLambda.groovy)"]
        Assume["Asume Rol IAM por cuenta/ambiente"]
        InitVars["Stage: Parameter validation (initVars)"]
        PropJson["Catálogo: resources/properties-lambda.json"]
        Sec["Stages: Semgrep / Sonar / Checkmarx"]
        BuildOrDl{"¿Es Integración?"}
        Build["Stage: Build (Crea lambda.zip)"]
        DlArt["Stage: Download Artifact (Baja lambda.zip de Artifactory)"]
        CloneTF["Stage: Download Terraform Modules"]
        WriteTfVars["Stage: TFVars construction (Crea .auto.tfvars)"]
        DeployTF["Stage: Deploy (terraform init + apply)"]
        Post["Upload Artifactory + Confluence + Metadata"]
    end

    subgraph RepoTF["3. Módulo Terraform (cc-inf-lambda-terraform)"]
        TF["datasources.tf + locals.tf + main.tf"]
    end

    RepoDev --> Assume --> InitVars
    PropJson --> InitVars
    InitVars --> Sec --> BuildOrDl
    BuildOrDl -->|Sí| Build --> CloneTF
    BuildOrDl -->|No: QA/UAT/Prod| DlArt --> CloneTF
    RepoTF -->|git clone| CloneTF
    CloneTF --> WriteTfVars --> DeployTF --> Post
```

---

## 2. Análisis Paso a Paso de la Pipeline (`libraries/deployLambda.groovy`)

Todo el flujo arranca en la función principal **`fullDeployment()`** dentro de `deployLambda.groovy`.

### Paso 2.1: Detección del Ambiente y Asunción de Rol IAM en AWS
- **Archivos involucrados**: `deployLambda.groovy` (`fullDeployment()`) $\rightarrow$ `General.groovy` (`getCredentialsForAssumeRole()`) $\rightarrow$ `Aws.groovy` (`assumeRole()`).
- **¿Qué hace paso a paso?**:
  1. Evalúa el nombre del Job/Rama en Jenkins (`env.JOB_NAME`):
     - `.../integration` $\rightarrow$ `awsEnvironment = "integracion"`
     - `.../qa` $\rightarrow$ `awsEnvironment = "qa"`
     - `.../uat` $\rightarrow$ `awsEnvironment = "uat"`
     - `.../fix` $\rightarrow$ `awsEnvironment = "fix"`
  2. Lee `aws/parameters.json` para verificar el Security Group (`SG-PF-LBD-NEW`) y ejecuta `aws sts assume-role` hacia la cuenta de AWS que corresponde a ese ambiente:
     | Ambiente | Cuenta AWS Destino | Rol IAM Asumido |
     | :--- | :--- | :--- |
     | **`integracion`** | `640168454034` | `arn:aws:iam::640168454034:role/pf_assume_role_ec2_jenkins` |
     | **`qa`** | `911167887987` | `arn:aws:iam::911167887987:role/pf_assume_role_ec2_jenkins` |
     | **`fix`** | `440744215479` | `arn:aws:iam::440744215479:role/MW-DEVSECOPS` |
     | **`uat`** | `888577038783` | `arn:aws:iam::888577038783:role/MW-DEVSECOPS` |
     | **`prod`** | `438465152979` | `arn:aws:iam::438465152979:role/MW-DEVSECOPS` |
  3. Envuelve toda la ejecución dentro de **`withAWSEnv(tempCredentials, awsRegion)`**, inyectando en las variables de entorno de la sesión:
     - `AWS_ACCESS_KEY_ID`
     - `AWS_SECRET_ACCESS_KEY`
     - `AWS_SESSION_TOKEN`
     - `AWS_REGION="us-east-1"`

---

### Paso 2.2: Stage `Parameter validation` (`General.initVars`)
- **Archivos involucrados**: `General.groovy` (`initVars()`) $\rightarrow$ `Parametry.groovy` (`dataParameters()`, `dataParametersJson()`, `leeEnvCICD()`, `obtenerParametrosAWS()`, `readLayersParameters()`, `compareLambdaAndLayersRuntime()`).
- **¿Qué hace paso a paso?**:
  1. **Lee `aws/parameters.json`** del repositorio de la Lambda y lo guarda en el mapa `initVars` (`cicdInfo`).
  2. **Carga `resources/properties-lambda.json`** para conocer la configuración del ambiente.
  3. **Obtiene el nombre del Bucket S3 para el estado de Terraform**:
     - Consulta en AWS SSM Parameter Store el parámetro **`var-pf-generic-s3terraformbackend`** (con `aws ssm get-parameter`) y guarda el nombre del bucket en `cicdInfo.s3`.
  4. **Separa Layers de terceras cuentas**:
     - Si en `lambda_layers` viene un ARN completo (`arn:aws:...`), `removeAndReturnAwsArn()` lo extrae y lo guarda en `initVars.thirdPartyLayer`.
  5. **Valida Parámetros SSM y Secretos (`env.cicd.json`)**:
     - Lee la lista `Parameters` de `env.cicd.json`, verifica que cada parámetro exista en AWS SSM Parameter Store (`aws ssm get-parameter`) y escribe `.env.json`. Si falta alguno, el pipeline falla inmediatamente.
     - Lee la lista `Secrets` de `env.cicd.json` y registra su trazabilidad.
  6. **Descarga y Valida Compatibilidad de Lambda Layers**:
     - Descarga temporalmente el `.zip` de cada Layer listado en `lambda_layers` (`getLayerAWS()`).
     - Ejecuta **`compareLambdaAndLayersRuntime()`**: consulta en AWS (`aws lambda list-layer-versions`) los `CompatibleRuntimes` de cada Layer y verifica que contengan el `runtime` de la Lambda. Si un Layer no es compatible con el runtime de la Lambda, detiene el despliegue con error.

---

### Paso 2.3: Stages de Seguridad y Calidad (`Semgrep`, `Sonar`, `Checkmarx`)
- **Cuándo se ejecutan**: En los ambientes `integracion`, `qa` y `fix`.
- **¿Qué hacen?**:
  1. **`Semgrep`**: Escanea el código fuente con reglas personalizadas (`custom_rules_python.yaml`). En `integracion` solo advierte (`catchError`), pero en `qa` y `fix` bloquea el pipeline si hay hallazgos (`failOnFindings: true`).
  2. **`Sonar`**: En `integracion` ejecuta el escaneo hacia SonarQube; en `qa` revisa el último análisis y genera el reporte en PDF (`sonar-html2pdf`).
  3. **`Checkmarx`**: Corre en una rama paralela (`parallel`) para análisis estático de vulnerabilidades (SAST).

---

### Paso 2.4: Stage `Build` vs `Download Artifact` (Creación u Obtención de `lambda.zip`)
- **Archivos involucrados**: `Compilacion.groovy` (`compilaImagen()`) y `Artifactory.groovy` (`downloadBinary()`).
- **Regla de Oro aplicada (*Build Once, Deploy Many*)**:
  - **Caso A — Ambiente `integracion` (o `fix`): `Stage('Build')`**:
    - **Si `runtime` contiene `"python"`**:
      Comprime el código de la raíz en **`lambda.zip`** excluyendo archivos de configuración, pruebas y reportes:
      ```bash
      zip -r lambda.zip ./* -x '*.tf' '*.tfvars' '*.zip' Jenkinsfile *.txt test_app.py ...
      ```
    - **Si `runtime` contiene `"node"`**:
      Genera un `Dockerfile` temporal con `FROM node:20.8` (o `24`), construye una imagen Docker y ejecuta dentro del contenedor:
      ```bash
      npm install; npm run build; cd /app/dist/src/ ; zip -r ./lambda.zip * -q; mv /app/dist/src/lambda.zip /app/
      ```
  - **Caso B — Ambientes `qa`, `uat`, `prod`: `Stage('Download Artifact')`**:
    - **NO recompila el código fuente**.
    - Busca en **JFrog Artifactory** el artefacto certificado en el ambiente previo (`qa` descarga del repo `dev`; `uat` descarga de `snapshot`; `prod` descarga de `stage`), lo descarga y extrae `lambda.zip` en el workspace.

---

### Paso 2.5: Stage `Download Terraform Modules` (Clonado y Configuración del Backend S3)
- **Archivos involucrados**: `General.groovy` (`downloadTerraformModules()`) $\rightarrow$ `Git.groovy` (`cloneLbdTerraformModules()`) + `Parametry.groovy` (`setTerraformKey()`).
- **¿Qué hace paso a paso?**:
  1. **Clona el repositorio de Terraform**:
     ```bash
     rm -rf cc-inf-lambda-terraform ;
     git clone -b master ${gitlabURL}devsecops/utilerias/lambdas/terraform/infrastructure-modules/cc-inf-lambda-terraform.git ;
     mv cc-inf-lambda-terraform/*.tf . ;
     rm -rf cc-inf-lambda-terraform
     ```
     Con esto, `providers.tf`, `variables.tf`, `datasources.tf`, `locals.tf`, `main.tf` y `outputs.tf` quedan en la raíz del workspace junto a `lambda.zip`.
  2. **Reemplaza las plantillas del Backend S3 en `main.tf` (`setTerraformKey()`)**:
     En el repositorio `cc-inf-lambda-terraform`, el bloque `backend "s3"` de `main.tf` viene con marcadores comodín:
     ```hcl
     terraform {
       backend "s3" {
         bucket         = "{{S3NAME}}"
         key            = "{{TFSTATE}}"
         region         = "{{AWSREGION}}"
         dynamodb_table = "ddb-lock-{{S3NAME}}"
         encrypt        = true
       }
     }
     ```
     El método `setTerraformKey()` abre `main.tf` y reemplaza:
     - `{{S3NAME}}` $\rightarrow$ Nombre del bucket obtenido de SSM (`cicdInfo.s3`).
     - `{{TFSTATE}}` $\rightarrow$ `${microserviceName.toLowerCase()}-cicd-${area}-${environment}` (nota: si es `fix` usa `uat`; si es `preprod` usa `prod`).
     - `{{AWSREGION}}` $\rightarrow$ `us-east-1`.

---

### Paso 2.6: Stage `TFVars construction` (`Parametry.writeTfvars`)
- **Archivo involucrado**: `Parametry.groovy` (`writeTfvars()`).
- **¿Qué hace?**:
  Construye dinámicamente el archivo **`aws/aws-params-${environment_json}.auto.tfvars`** uniendo 3 orígenes de datos:
  1. **Desde `aws/parameters.json` (Repositorio del desarrollador)**:
     - `function_name`, `handler`, `runtime`, `memory_size`, `timeout`, `lambda_architecture`, `source_file`, `configScheduler`, `schedule_expression`, `lambda_layers`.
     - Si el nombre de la función contiene `"AUTHORIZE"` o `"authproc"`, activa automáticamente `authorizer_lbd = true`.
     - Si `configScheduler == true`, ejecuta `setConfigScheduler()` para limpiar reglas antiguas de EventBridge Rules (`aws events remove-targets` / `delete-rule`) antes de que Terraform cree los nuevos horarios en EventBridge Scheduler.
  2. **Desde `resources/properties-lambda.json` (Catálogo interno de la librería)**:
     - Según el ambiente y el Security Group, obtiene `vpc_tagName`, `subnet_ids`, `shortcut_business_unit`, `policy_names_to_attach` y `kms_key_arn`.
     - *(Regla especial de Security Group)*: Si en `parameters.json` el grupo es `SG-PF-LBD-NEW` y el ambiente es `uat`, `fix`, `preprod` o `prod`, lo cambia automáticamente a `["SG-PF-LAMBDAS"]`.
  3. **Desde AWS SSM Parameter Store y Secrets Manager (Consultas en vivo a AWS)**:
     - **`kms_alias_log_group`**: Consulta `VAR_PF_TRANSVERSAL_INF_KMS_CW_LOG_GROUP_APPS` (o `VAR_CC_...` para LMS).
     - **`dlq_sns_name`**: Consulta `VAR_PF_TRANSVERSAL_BE_SNS_DQL_LAMBAS`.
     - **`kafkaCluster`**: Consulta `VAR_PF_TRANSVERSAL_INF_KAFKA_CLUSTER_ARN`.
     - **OpenTelemetry (`enableOtelSidecar`)**: Si está activo, descarga secretos de `SM_PF_TRANSVERSAL_BE_OTEL_LAMBDA_NODE` y agrega el Layer transversal de OpenTelemetry (`addThirdPartyLayer()`).
     - **Variables de entorno automáticas (`lambda_environment.variables`)**:
       Inyecta `ENDPOINT = "HTTP:3000"`, `SERVICE_NAME = "pf-secim"`, `TZ = "US/Eastern"`, `VAR_PF_TRANSVERSAL_BE_LOGLEVEL` (`"DEBUG"` en ambientes bajos, `"INFO"` en `prod`), `VAR_PF_TRANSVERSAL_BE_ENVIRONMENT` (`DEVELOPMENT`, `QA`, `STAGE`, `PROD`) y `VAR_PF_TRANSVERSAL_BE_ALLOWTESTDATE=true` (solo fuera de `prod`).

---

### Paso 2.7: Stage `Deploy` (`Compilacion.ejecutaDeploy`)
- **Archivos involucrados**: `General.groovy` (`deployLambda()`) $\rightarrow$ `Compilacion.groovy` (`ejecutaDeploy()`).
- **¿Qué hace paso a paso?**:
  1. **Candados de seguridad por nombre**:
     - Prohibido desplegar en `prod` si el nombre contiene `"assessment"`.
     - Prohibido desplegar fuera de `integracion` si el nombre contiene `"sandbox"`.
  2. **Ejecución de Terraform**:
     ```bash
     terraform init -reconfigure -upgrade
     cp aws/aws-params-${environmentAux}.auto.tfvars terraform.tfvars
     terraform apply -lock=false -var-file="aws/aws-params-${environmentAux}.auto.tfvars" -auto-approve
     rm terraform.tfvars
     ```
  3. **Notificación**: Envía mensaje de éxito o fallo a Telegram.

---

### Paso 2.8: Stages Post-Despliegue (`Upload Artifactory`, `Confluence`, `sendDeploymentMetadata`)
1. **`Upload Artifactory` (`Artifactory.artifactoryFlow`)**:
   - Consulta en Artifactory la última versión publicada (ej. `0.0.1`) y calcula la siguiente (`0.0.2`).
   - En `integracion` (`dev`), `fix` o `cicd`, empaqueta en un solo `.zip` el artefacto compilado junto con sus descriptores:
     `zip -r ${nombreLambda}.zip lambda.zip aws/parameters.json env.cicd.json`
   - Lo sube al repositorio `local-${nombreLambda}-${type}/${newVersion}/` y limpia versiones antiguas conservando solo las **3 más recientes**.
2. **`Upload evidences to Confluence`**:
   - Adjunta los PDFs de evidencias (`cx_result-${envName}.pdf` y reporte de Sonar) en Confluence.
3. **`sendDeploymentMetadata` (Bloque `finally`)**:
   - Invoca con `aws lambda invoke` la Lambda de gobierno `LBD-PF-SANDBOX-MANAGEMENT-COMPONENTS-DATA-ARCHUB-NJ-ARC` enviando commit, autor, ticket de Jira, versión desplegada, resultados de Sonar/Semgrep, cuenta AWS, VPC y dependencias de SSM/Secrets Manager.

---

## 3. El Catálogo `resources/properties-lambda.json` Explicado a Fondo

Este archivo actúa como una **matriz de configuración por Ambiente y tipo de Security Group** (`SG-PF-LBD-NEW`, `SG-LBD-AUTHORIZER`, `SG-LBD-SUBMITJOB`):

```json
"integracion": {
    "SG-PF-LBD-NEW": {
        "vpc_tagName": "VPC-PF-MIDDLE-DEV",
        "subnet_ids": ["subnet-pf-middle-nrt-private-2a", "subnet-pf-middle-nrt-private-2b"],
        "profileAWS": "purpose-financial",
        "shortcut_business_unit": "pf",
        "policy_names_to_attach": ["MW-LAMBDAS-GENERIC","AWSLambdaBasicExecutionRole-VPC"],
        "kms_key_arn": "arn:aws:kms:us-east-1:640168454034:key/831c2d72-c044-4ef0-81cd-5aba2468ea79"
    }
}
```

| Propiedad | ¿Qué es en AWS y para qué sirve? | ¿Dónde termina en Terraform? |
| :--- | :--- | :--- |
| **`vpc_tagName`** | Nombre (`tag:Name`) de la **red privada virtual (VPC)** donde se alojará la Lambda para comunicarse con bases de datos y servicios privados internos. | `var.vpc_config.vpc_tagName` $\rightarrow$ buscado por `data "aws_vpc" "default"` en `datasources.tf`. |
| **`subnet_ids`** | Nombres (`tag:Name`) de las **subredes privadas** dentro de la VPC. Se asignan múltiples subredes en distintas Zonas de Disponibilidad (`2a`, `2b`, `2c`) para **Alta Disponibilidad**. | `var.vpc_config.tags_name_subnets` $\rightarrow$ buscado por `data "aws_subnets" "default"` en `datasources.tf`. |
| **`profileAWS`** | Identificador del área o línea de negocio (`purpose-financial` o `loan-management-system`). | Usado por `setTerraformKey()` para construir el nombre único del archivo `.tfstate` en S3. |
| **`shortcut_business_unit`** | Abreviatura de la unidad de negocio (`"pf"` o `"lms"`). | `var.shortcut_business_unit` en `variables.tf`. |
| **`policy_names_to_attach`** | Lista de **políticas IAM** que se adjuntan al Rol de Ejecución de la Lambda (`AWSLambdaBasicExecutionRole-VPC` para logs y tarjetas de red ENI en la VPC + `MW-LAMBDAS-GENERIC` para permisos comunes). | `var.policy_names_to_attach` $\rightarrow$ enviado al `module "lambda-role"` en `main.tf`. |
| **`kms_key_arn`** | ARN de la **llave criptográfica KMS** administrada por la empresa (CMK) en esa cuenta de AWS para cifrar las variables de entorno de la Lambda. | `var.lambda_environment.kms_key_arn` $\rightarrow$ asignado en `aws_lambda_function.default` (`main.tf`). |

---

## 4. Análisis Detallado del Módulo Terraform Clonado (`cc-inf-lambda-terraform`)

Una vez que la pipeline clona `cc-inf-lambda-terraform` y genera el archivo `.auto.tfvars`, Terraform procesa sus **6 archivos `.tf`**:

### 4.1 `providers.tf`
Descarga los dos proveedores necesarios:
- **`hashicorp/aws` (`6.56.0`)**: Para interactuar con todos los servicios de AWS.
- **`hashicorp/random` (`3.5.0`)**: Para generar cadenas aleatorias de 4 caracteres (`random_string`).

---

### 4.2 `datasources.tf` (Consultas `data` a recursos existentes en AWS)
En lugar de crear redes o llaves de seguridad desde cero, busca en AWS los recursos que los equipos de Redes y Seguridad ya aprovisionaron:
- **`data "aws_vpc" "default"`**: Busca el ID de la VPC filtrando por `tag:Name = var.vpc_config.vpc_tagName`.
- **`data "aws_subnets" "default"`**: Busca los IDs de las subredes filtrando por `tag:Name = var.vpc_config.tags_name_subnets`.
- **`data "aws_security_group" "find_by_tagName"`**: Recorre con `for_each` los nombres de Security Groups y obtiene sus IDs dentro de la VPC.
- **`data "aws_iam_role" "find_by_name"`**: Solo se ejecuta si `var.is_create_role == false` (`count = var.is_create_role ? 0 : 1`) para buscar un rol IAM preexistente.
- **`data "aws_lambda_layer_version" "lambda_layers"`**: Recorre `var.layer_names` y obtiene el ARN de la última versión de cada Layer.
- **`data "aws_sns_topic" "this"`**: Busca el ARN del tópico SNS (`var.dlq_sns_name`) para el buzón de errores (DLQ).
- **`data "aws_kms_alias" "this"`**: Busca el ARN de la llave KMS (`alias/${var.kms_alias_log_group}`) para cifrar el grupo de logs de CloudWatch.
- **`data "aws_caller_identity" "current"`**, **`data "aws_region" "aws_current_region"`**, **`data "aws_partition" "current"`**: Obtienen el Account ID, la región (`us-east-1`) y la partición (`aws`).

---

### 4.3 `locals.tf` (Transformación de datos y lógica interna)
Los bloques `locals` procesan y dan formato a los datos antes de pasarlos a `main.tf`:
1. **`layers`**:
   ```hcl
   layers = [for name in var.layer_names : data.aws_lambda_layer_version.lambda_layers[name].arn]
   ```
   Transforma la lista de nombres cortos de layers en la lista de sus ARNs completos.
2. **`log_retention`**:
   Diccionario que define **14 días** de retención de logs para `dev`, `integracion`, `integration`, `qa`, `stage` y **731 días (2 años)** para `prod`.
3. **`scheduler_target_role_arn`**:
   Construye el ARN del rol IAM que usará EventBridge Scheduler (`arn:aws:iam::<account_id>:role/PF-EB-SCHEDULER-TRIGGER`).
4. **`valid_schedule_expression`** y **`rule_names`**:
   Si `var.schedule_expression` contiene horarios (ej. `["cron(0 8 * * ? *)", "cron(0 20 * * ? *)"]`), usa `zipmap` y `range` para emparejar cada horario con un código corto (`"R1"`, `"R2"`...), necesario para nombrar las reglas en EventBridge sin caracteres inválidos.

---

### 4.4 `main.tf` (Las 8 piezas de infraestructura que CREA en AWS)

1. **`terraform { backend "s3" { ... } }`**:
   Configura el guardado del estado `.tfstate` en el bucket S3 con bloqueo en DynamoDB (`ddb-lock-<bucket>`).
2. **`aws_cloudwatch_log_group.default`**:
   Crea el grupo de logs `/aws/lambda/${var.function_name}` con la retención de días de `local.log_retention` y cifrado con la llave KMS de `data.aws_kms_alias.this.arn`.
3. **`module "lambda-role"`**:
   Si `var.is_create_role == true`, invoca el módulo remoto `cc-rsc-iam-role-terraform.git` pasando el nombre de la función en minúsculas, el `kafkaCluster` y la lista `policy_names_to_attach` para crear el Rol IAM de ejecución de la Lambda.
4. **`aws_lambda_function.default`**:
   Crea la función AWS Lambda principal:
   - `function_name = upper(var.function_name)` (nombre siempre en mayúsculas).
   - `source_code_hash = filebase64sha256("lambda.zip")` (detecta cambios en el paquete compilado).
   - `layers`: Une `local.layers` con el layer externo si `needs_third_party == true`.
   - `dynamic "vpc_config"`: Conecta la Lambda a las Subnets y Security Groups encontrados por `datasources.tf`.
   - `environment`: Configura las variables de entorno cifradas con `kms_key_arn`.
   - `tracing_config { mode = "Active" }`: Activa trazabilidad con **AWS X-Ray**.
   - `dead_letter_config`: Conecta el tópico SNS como **Dead Letter Queue (DLQ)**.
   - `depends_on = [aws_cloudwatch_log_group.default]`: Garantiza que el grupo de logs exista antes que la Lambda.
5. **`aws_lambda_function_event_invoke_config.example`**:
   Configura invocaciones asíncronas en modo *Fail Fast*: `maximum_retry_attempts = 0` (sin reintentos automáticos) y `maximum_event_age_in_seconds = 60`.
6. **`aws_lambda_alias.default`**:
   Si se definen `var.aliases`, crea alias apuntando a versiones específicas y pesos de tráfico (`routing_config`).
7. **`aws_lambda_permission.default`**:
   Si `var.authorizer_lbd == true`, crea el permiso para que **API Gateway** (`apigateway.amazonaws.com`) pueda invocar la función Lambda.
8. **`aws_scheduler_schedule.lambda_schedule` + `aws_lambda_permission.allow_scheduler`**:
   Si `var.configScheduler == true`, crea un programador en **Amazon EventBridge Scheduler** (`SCHED-<nombre>-R1`, `R2`...) por cada expresión cron en zona horaria `US/Eastern`, y crea el permiso correspondiente para que `scheduler.amazonaws.com` invoque la Lambda.
