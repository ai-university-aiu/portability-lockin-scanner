CREATE MODEL churn FROM customers TARGET churned FUNCTION predict_churn
IAM_ROLE default SETTINGS (S3_BUCKET 'example-bucket');
UNLOAD ('select * from customers') TO 's3://example-bucket/out' IAM_ROLE default;
