SELECT * FROM PREDICT(MODEL = @model, DATA = dbo.input AS d, RUNTIME = ONNX) WITH (score float) AS p;
