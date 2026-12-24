#!/bin/bash
#SBATCH --nodes=2
#SBATCH --ntasks-per-node=1
#SBATCH --gres=gpu:4
srun torchrun --nnodes=$SLURM_NNODES --nproc-per-node=4 train.py
