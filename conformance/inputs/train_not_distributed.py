import tensorflow as tf
strategy = tf.distribute.MirroredStrategy()
with strategy.scope():
    model = build()
for batch in dataset:
    with tf.GradientTape() as tape:
        loss = model(batch)
