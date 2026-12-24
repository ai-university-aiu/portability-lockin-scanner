import pandas
from sklearn.linear_model import LogisticRegression

frame = pandas.read_csv("data/customers.csv")
model = LogisticRegression()
