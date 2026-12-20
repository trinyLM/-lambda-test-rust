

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

Write-Host "`n=== 0. Compilando y empaquetando Rust (cargo-lambda) en function.zip ===" -ForegroundColor Cyan
# Si no se definio CARGO_TARGET_DIR, usamos C:\cargo-target fuera de OneDrive
# para evitar bloqueos de Smart App Control (os error 4551) en Windows 11.
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = "C:\cargo-target"
}
Write-Host "Directorio de compilacion (CARGO_TARGET_DIR): $env:CARGO_TARGET_DIR" -ForegroundColor DarkCyan

cargo lambda build --release --output-format zip
if ($LASTEXITCODE -ne 0) {
    throw "Error al compilar la Lambda en Rust con cargo lambda build."
}

$BootstrapZip = Join-Path $env:CARGO_TARGET_DIR "lambda\$RepoName\bootstrap.zip"
if (-not (Test-Path $BootstrapZip)) {
    throw "No se encontro el paquete compilado en: $BootstrapZip"
}

Copy-Item -Path $BootstrapZip -Destination .\function.zip -Force
Write-Host "Paquete listo en .\function.zip (origen: $BootstrapZip)" -ForegroundColor DarkCyan

Write-Host "`n=== 1. Verificando instalacion de Terraform ===" -ForegroundColor Cyan
terraform -version

Write-Host "`n=== 2. Inicializando Terraform (providers y backend S3 dinamico) ===" -ForegroundColor Cyan
terraform init -reconfigure -backend-config="key=$BackendKey"
if ($LASTEXITCODE -ne 0) { throw "Error en terraform init." }

Write-Host "`n=== 3. Validando sintaxis de los archivos .tf ===" -ForegroundColor Cyan
terraform fmt
terraform validate
if ($LASTEXITCODE -ne 0) { throw "Error en terraform validate." }

Write-Host "`n=== 4. Generando plan de despliegue (terraform plan) ===" -ForegroundColor Cyan
terraform plan -var-file="$VarFile" -var="lambda_name=$RepoName" -out=tfplan
if ($LASTEXITCODE -ne 0) { throw "Error en terraform plan." }

# Preguntar confirmacion antes de aplicar cambios reales en AWS
$confirmacion = Read-Host "`n¿Deseas aplicar estos cambios en AWS? (escribe 'si' para continuar)"
if ($confirmacion -eq "si") {
    Write-Host "`n=== 5. Desplegando en AWS (terraform apply) ===" -ForegroundColor Green
    terraform apply "tfplan"
    if ($LASTEXITCODE -ne 0) { throw "Error en terraform apply." }
    Remove-Item "tfplan" -ErrorAction SilentlyContinue
    Write-Host "`n¡Despliegue completado con éxito!" -ForegroundColor Green
}
else {
    Remove-Item "tfplan" -ErrorAction SilentlyContinue
    Write-Host "`nDespliegue cancelado por el usuario." -ForegroundColor Yellow
}
