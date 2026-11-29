# Makes fixtures/volumes/sphere.vdb: a soft ball of smoke (density 1 at
# the centre falling to 0 at radius 6 voxels) with heat in its upper half.
import sys, math, pyopenvdb as vdb
out = sys.argv[1]
half = len(sys.argv) > 2 and sys.argv[2] == "half"
d = vdb.FloatGrid(); d.name = "density"
t = vdb.FloatGrid(); t.name = "temperature"
da = d.getAccessor(); ta = t.getAccessor()
R = 6
for x in range(-R, R+1):
  for y in range(-R, R+1):
    for z in range(-R, R+1):
      r = math.sqrt(x*x+y*y+z*z)
      if r < R:
        da.setValueOn((x,y,z), 1.0 - r/R)
        if y > 0: ta.setValueOn((x,y,z), y / R)
for g in (d, t):
  g.transform = vdb.createLinearTransform(voxelSize=0.1)
  if half: g.saveFloatAsHalf = True
vdb.write(out, grids=[d, t])
