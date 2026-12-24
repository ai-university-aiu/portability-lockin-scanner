import sagemaker
from google.cloud import aiplatform, storage
from azure.ai.ml import MLClient
from google_cloud_pipeline_components.v1.bigquery import BigqueryQueryJobOp

role = sagemaker.get_execution_role()
target = f"gs://{bucket}/model"
