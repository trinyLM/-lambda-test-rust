

$ErrorActionPreference = "Stop"

# Ambiente y deteccion automatica del nombre del repositorio
$environmentAux = "dev"
$RepoName = Split-Path -Leaf (Get-Location)
$VarFile = "aws-params-$environmentAux.auto.tfvars"
$BackendKey = "lambdas/$RepoName/terraform.tfstate"

Write-Host "==========================================================" -ForegroundColor Yellow
Write-Host " Proyecto / Lambda detectada : $RepoName" -ForegroundColor Yellow
Write-Host " Ambiente (tfvars)           : $VarFile" -ForegroundColor Yellow
Write-Host " Estado remoto en S3 (key)   : $BackendKey" -ForegroundColor Yellow
Write-Host "==========================================================" -ForegroundColor Yellow

Write-Host "`n=== 0. Empaquetando codigo Python en function.zip ===" -ForegroundColor Cyan
Compress-Archive -Path .\src\* -DestinationPath .\function.zip -Force

Write-Host "`n=== 1. Verificando instalacion de Terraform ===" -ForegroundColor Cyan
terraform -version

Write-Host "`n=== 2. Inicializando Terraform (providers y backend S3 dinamico) ===" -ForegroundColor Cyan
terraform init -reconfigure -backend-config="key=$BackendKey"

Write-Host "`n=== 3. Validando sintaxis de los archivos .tf ===" -ForegroundColor Cyan
terraform fmt
terraform validate

Write-Host "`n=== 4. Generando plan de despliegue (terraform plan) ===" -ForegroundColor Cyan
terraform plan -var-file="$VarFile" -var="lambda_name=$RepoName" -out=tfplan

# Preguntar confirmacion antes de aplicar cambios reales en AWS
$confirmacion = Read-Host "`n¿Deseas aplicar estos cambios en AWS? (escribe 'si' para continuar)"
if ($confirmacion -eq "si") {
    Write-Host "`n=== 5. Desplegando en AWS (terraform apply) ===" -ForegroundColor Green
    terraform apply "tfplan"
    Remove-Item "tfplan" -ErrorAction SilentlyContinue
    Write-Host "`n¡Despliegue completado con éxito!" -ForegroundColor Green
}
else {
    Remove-Item "tfplan" -ErrorAction SilentlyContinue
    Write-Host "`nDespliegue cancelado por el usuario." -ForegroundColor Yellow
}
