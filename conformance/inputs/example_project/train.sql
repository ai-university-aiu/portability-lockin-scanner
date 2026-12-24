-- BigQuery training query for the example project
CREATE OR REPLACE MODEL `shop.churn_model`
TRANSFORM (
  ML.STANDARD_SCALER(age) OVER () AS age,
  churned
)
OPTIONS (model_type = 'LOGISTIC_REG', input_label_cols = ['churned'])
AS SELECT age, churned FROM `shop.customers`;
