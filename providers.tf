# 1. Bloque de configuración de Terraform:
# Define qué plugins (providers) necesita descargar Terraform cuando ejecutes "terraform init"
terraform {
  required_version = ">= 1.0.0"

  # Configuración del Estado Remoto en S3
  # Nota: El parámetro "key" (ruta dentro del bucket) se inyecta dinámicamente
  # desde deploy.ps1 usando: -backend-config="key=lambdas/<NOMBRE_REPO>/terraform.tfstate"
  backend "s3" {
    bucket       = "triny-terraform-states-841162666971" # Tu bucket en S3
    region       = "us-east-1"
    encrypt      = true # Cifra el estado en S3
    use_lockfile = true # Bloqueo nativo en S3 (Terraform 1.10+)
    assume_role = {
      role_arn = "arn:aws:iam::841162666971:role/devops-triny"
    }
  }


  required_providers {
    # Proveedor oficial para hablar con la API de AWS
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

# 2. Configuración del Proveedor de AWS:
# Usa tus credenciales locales de "aws configure" (local-devops-triny)
# y asume automáticamente el rol de despliegue "devops-triny"
provider "aws" {
  region = "us-east-1"

  assume_role {
    role_arn     = "arn:aws:iam::841162666971:role/devops-triny"
    session_name = "TerraformDeploySession"
  }
}
