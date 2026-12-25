# Where things lie: in the work folder that pipeline/fetch.sh filled, which run.sh names in $WORK.
import os

WORK = os.environ["WORK"]
# the extracted source model, which also receives what these scripts make
RAW = WORK + "/raw"
# the man's body as `bake --shape` writes it, and the steps between
HIS = WORK + "/male"
# a scanned woman, from the Human Reference Atlas
HRA = WORK + "/hra"
# the skin and the shapes of MakeHuman
MPFB = WORK + "/mpfb2"
