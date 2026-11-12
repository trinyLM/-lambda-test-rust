# Los bloques "output" muestran información útil en la terminal
# cuando termina de ejecutarse "terraform apply".

output "lambda_function_name" {
  description = "Nombre de la funcion Lambda creada en AWS"
  value       = aws_lambda_function.lambda_fn.function_name
}

output "lambda_function_arn" {
  description = "ARN (identificador unico en AWS) de la funcion Lambda"
  value       = aws_lambda_function.lambda_fn.arn
}

output "lambda_execution_role_arn" {
  description = "ARN del rol de ejecucion asignado a la Lambda"
  value       = aws_iam_role.lambda_exec_role.arn
}
