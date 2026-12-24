import tensorflow as tf
strategy = tf.distribute.MirroredStrategy()
spread = strategy.experimental_distribute_dataset(dataset)
for batch in spread:
    with tf.GradientTape() as tape:
        loss = model(batch)
