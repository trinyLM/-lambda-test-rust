# ==========================================================================
# PIEZA 1: Rol de Ejecución de la Lambda (IAM Role)
# ==========================================================================
# "resource" le indica a Terraform que debe CREAR un objeto real en AWS.
# Sintaxis: resource "<TIPO_DE_RECURSO_AWS>" "<NOMBRE_INTERNO_EN_TERRAFORM>"
resource "aws_iam_role" "lambda_exec_role" {
  # Mantiene el prefijo "lambda-" para cumplir con la política IAM de mínimo privilegio
  name = "lambda-${var.lambda_name}-exec-role"

  # Trust Policy (Política de confianza):
  # Le permite al servicio de AWS Lambda ("lambda.amazonaws.com") asumir este rol.
  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Action = "sts:AssumeRole"
        Effect = "Allow"
        Principal = {
          Service = "lambda.amazonaws.com"
        }
      }
    ]
  })
}

# ==========================================================================
# PIEZA 2: Permisos de Logs en CloudWatch para el Rol de la Lambda
# ==========================================================================
# Adjunta la política administrada por AWS "AWSLambdaBasicExecutionRole" al rol anterior.
resource "aws_iam_role_policy_attachment" "lambda_basic_logs" {
  role       = aws_iam_role.lambda_exec_role.name
  policy_arn = "arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole"
}

# ==========================================================================
# PIEZA 3: La Función AWS Lambda
# ==========================================================================
resource "aws_lambda_function" "lambda_fn" {
  function_name = var.lambda_name
  description   = "Lambda ${var.lambda_name} (${var.environment}) en Rust desplegada con Terraform"

  # Ruta al .zip generado previamente por cargo-lambda en deploy.ps1
  # (contiene en su raiz el binario ejecutable de Linux llamado "bootstrap")
  filename = "${path.module}/function.zip"

  # Función nativa de Terraform que calcula el hash SHA256 en Base64 del .zip:
  # Si modificas src/main.rs y generas un nuevo function.zip, este hash cambia
  # y Terraform detecta automáticamente que debe subir el nuevo binario a AWS.
  source_code_hash = filebase64sha256("${path.module}/function.zip")

  # ARN del Rol de Ejecución creado en la Pieza 1
  role = aws_iam_role.lambda_exec_role.arn

  # Para Custom Runtime (provided.al2023), AWS busca y ejecuta el binario "bootstrap" en la raiz del .zip
  handler = "bootstrap"

  # Parámetros leídos desde aws-params-${environmentAux}.auto.tfvars
  runtime     = var.runtime
  timeout     = var.timeout
  memory_size = var.memory_size
}
