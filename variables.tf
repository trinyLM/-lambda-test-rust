# ==========================================================================
# VARIABLES DE ENTRADA DE TERRAFORM
# ==========================================================================
# Se inyectan desde deploy.ps1 usando:
# -var-file="aws-params-${environmentAux}.auto.tfvars" y -var="lambda_name=${RepoName}"

variable "lambda_name" {
  description = "Nombre dinamico de la funcion Lambda basado en el repositorio"
  type        = string
}

variable "environment" {
  description = "Ambiente de despliegue (dev, qa, prod)"
  type        = string
}

variable "runtime" {
  description = "Entorno de ejecucion en AWS Lambda (provided.al2023 para binarios compilados como Rust)"
  type        = string
  default     = "provided.al2023"
}

variable "timeout" {
  description = "Tiempo maximo de ejecucion de la Lambda en segundos"
  type        = number
  default     = 10
}

variable "memory_size" {
  description = "Memoria RAM asignada a la Lambda en MB"
  type        = number
  default     = 128
}
