// ============================================================================
// Jenkinsfile homólogo a deploy.ps1 para AWS Lambda en Rust + Terraform
// Agente objetivo: Linux / Contenedor Docker (comandos sh)
// Flujo: Automático sin pausa (compila -> init -> validate -> plan -> apply)
// ============================================================================

pipeline {
    agent any

    options {
        disableConcurrentBuilds()
        // Opcionales (descomenta solo si tienes estos plugins instalados en Jenkins):
        // timestamps()
        // ansiColor('xterm')
    }

    parameters {
        choice(
            name: 'ENVIRONMENT',
            choices: ['dev', 'qa', 'prod'],
            description: 'Ambiente de despliegue (corresponde a aws-params-<ENVIRONMENT>.auto.tfvars)'
        )
    }

    environment {
        // Si prefieres usar Jenkins Credentials en lugar de ~/.aws/credentials del contenedor,
        // descomenta las siguientes lineas y crea credenciales tipo "Secret text" o "AWS Credentials":
        // AWS_ACCESS_KEY_ID     = credentials('aws-local-devops-access-key')
        // AWS_SECRET_ACCESS_KEY = credentials('aws-local-devops-secret-key')
        AWS_DEFAULT_REGION = 'us-east-1'

        // Ambiente seleccionado (fallback a 'dev' en la primera ejecucion del job)
        ENV_AUX = "${params.ENVIRONMENT ?: 'dev'}"
    }

    stages {
        stage('Preparar variables') {
            steps {
                script {
                    // Lee el nombre del paquete desde Cargo.toml (ej. "lambda-test-rust").
                    // A diferencia de deploy.ps1 (que usa el nombre de la carpeta local),
                    // en Jenkins la carpeta del workspace toma el nombre del Job; leer Cargo.toml
                    // garantiza que tanto target/lambda/<nombre>/bootstrap.zip como la ruta del
                    // estado en S3 (lambdas/<nombre>/terraform.tfstate) coincidan siempre.
                    env.LAMBDA_NAME = sh(
                        script: '''tr -d '\\r' < Cargo.toml | sed -n 's/^name *= *"\\([^"]*\\)"/\\1/p' | head -n 1''',
                        returnStdout: true
                    ).trim()

                    if (!env.LAMBDA_NAME) {
                        error('No se pudo obtener el nombre del paquete desde Cargo.toml.')
                    }

                    env.VAR_FILE    = "aws-params-${env.ENV_AUX}.auto.tfvars"
                    env.BACKEND_KEY = "lambdas/${env.LAMBDA_NAME}/terraform.tfstate"

                    echo """
==========================================================
 Proyecto / Lambda detectada : ${env.LAMBDA_NAME}
 Ambiente (tfvars)           : ${env.VAR_FILE}
 Estado remoto en S3 (key)   : ${env.BACKEND_KEY}
==========================================================
"""
                }
            }
        }

        stage('0. Compilar y empaquetar Rust (cargo-lambda)') {
            steps {
                sh '''
                    set -eu
                    export PATH="$HOME/.cargo/bin:$PATH"

                    echo "=== 0. Compilando y empaquetando Rust (cargo-lambda) en function.zip ==="
                    rustc --version
                    cargo --version
                    cargo lambda --version

                    TARGET_DIR="${CARGO_TARGET_DIR:-target}"
                    echo "Directorio de compilacion (TARGET_DIR): ${TARGET_DIR}"

                    cargo lambda build --release --output-format zip

                    BOOTSTRAP_ZIP="${TARGET_DIR}/lambda/${LAMBDA_NAME}/bootstrap.zip"
                    if [ ! -f "${BOOTSTRAP_ZIP}" ]; then
                        echo "ERROR: No se encontro el paquete compilado en: ${BOOTSTRAP_ZIP}" >&2
                        exit 1
                    fi

                    cp -f "${BOOTSTRAP_ZIP}" ./function.zip
                    ls -lh ./function.zip
                    echo "Paquete listo en ./function.zip (origen: ${BOOTSTRAP_ZIP})"
                '''
            }
        }

        stage('1. Verificar Terraform') {
            steps {
                sh '''
                    set -eu
                    echo "=== 1. Verificando instalacion de Terraform ==="
                    terraform -version
                '''
            }
        }

        stage('2. Inicializar Terraform (Backend S3)') {
            steps {
                sh '''
                    set -eu
                    echo "=== 2. Inicializando Terraform (providers y backend S3 dinamico) ==="
                    terraform init -input=false -reconfigure -backend-config="key=${BACKEND_KEY}"
                '''
            }
        }

        stage('3. Validar sintaxis de archivos .tf') {
            steps {
                sh '''
                    set -eu
                    echo "=== 3. Validando sintaxis de los archivos .tf ==="
                    terraform fmt
                    terraform validate
                '''
            }
        }

        stage('4. Generar plan de despliegue (terraform plan)') {
            steps {
                sh '''
                    set -eu
                    echo "=== 4. Generando plan de despliegue (terraform plan) ==="
                    if [ ! -f "${VAR_FILE}" ]; then
                        echo "ERROR: No existe el archivo de variables: ${VAR_FILE}" >&2
                        exit 1
                    fi

                    terraform plan -input=false \
                        -var-file="${VAR_FILE}" \
                        -var="lambda_name=${LAMBDA_NAME}" \
                        -out=tfplan
                '''
            }
        }

        stage('5. Desplegar en AWS (terraform apply)') {
            steps {
                sh '''
                    set -eu
                    echo "=== 5. Desplegando en AWS (terraform apply) ==="
                    terraform apply -input=false tfplan
                '''
            }
        }
    }

    post {
        always {
            sh 'rm -f tfplan'
        }
        success {
            echo "¡Despliegue de ${env.LAMBDA_NAME} (${env.ENV_AUX}) completado con éxito!"
        }
        failure {
            echo "El despliegue de ${env.LAMBDA_NAME ?: 'la Lambda'} falló. Revisa el Console Output de Jenkins."
        }
    }
}
