# Rigid-body rotation experiments

All observations and analytical comparison data are **simulated**. Internal
arithmetic and all authored quantities use f64 and canonical SI units. Cartesian
axes form a right-handed inertial frame with +z upward. State order is stable
model metadata, with initial conditions defined at simulation t=0.

These models are continuous smooth ODEs, separate from the planar sandbox contact
solver. They contain no restitution, collisions, finite material failure or
relativistic effects. Bounds in metadata define supported educational inputs;
they do not certify a physical material or integration accuracy. Refine dt or
adaptive tolerances for a given finite horizon. RK4 is not an energy-preserving
method. Tests establish only their named reference cases.

## Rolling rigid body

ID `classical.rolling-body`, version 1. Authored inputs are mass m [kg], rolling
radius r [m], inertia ratio beta=I/(mr²) [1], incline angle alpha [rad], static
friction coefficient mu_s [1], gravity magnitude g [m/s²], initial downhill
coordinate s0 [m] and velocity v0 [m/s]. State is `[s,v]`.

An ideal axisymmetric thin lamina rolls on an infinite fixed inclined plane. Its
symmetry axis is body e2/world y. The lamina mass lies in the body e1/e3 plane,
with I2=beta*m*r², I1=I3=I2/2. The effective radius bounds its support; 0<beta<=1
allows different radial mass distributions. The plane downhill tangent is
`t=(cos alpha,0,-sin alpha)` and upward normal is `n=(sin alpha,0,cos alpha)`.
The observed center is `position=s*t+r*n`, not a marker on the rolling rim.

No slip gives theta=s/r about +y and omega=v/r, with phase zero at s=0.
Newton translation and moment about the CM give

```
s' = v
v' = a = g sin(alpha)/(1+beta)
F_static = m g sin(alpha) beta/(1+beta)      [N, uphill]
N = m g cos(alpha)                         [N]
```

The constructor rejects `mu_s < beta*tan(alpha)/(1+beta)`; insufficient friction
requires a distinct slipping model. Static friction has no dissipative power at
the stationary contact point. No slip and no rolling resistance apply even to
initial uphill velocity: acceleration/friction directions do not flip at v=0.
At alpha=0, zero static friction is admissible. There are no edges or stopping
events. Energy is `m(1+beta)v²/2 + mg*position_z`, and rotational angular momentum
about CM is `(0,I2*v/r,0)`; translational/orbital momentum is excluded. The torque
channel is net torque about the CM from contact, `(0,I2*a/r,0)`.

Analytical position/velocity overlays use the constant-a trajectory from the
same authored initial conditions. The no-slip friction domain, independent
fixture and energy/reference tests are in `rotation/tests.rs`.

## Torsion pendulum

ID `classical.torsion-pendulum`, version 1. State `[theta,omega]`, units rad and
rad/s. Axial inertia I [kg*m²], torsion stiffness kappa [N*m/rad], marker radius
r [m] and initial theta/omega are authored inputs. SI treats radians as
dimensionless, while units retain their meaning.

```
theta' = omega
omega' = -(kappa/I) theta
E = I omega²/2 + kappa theta²/2                 [J]
L = (0,0,I omega)                              [kg*m²/s]
tau = (0,0,-kappa theta)                        [N*m]
```

The rotor is an ideal thin axisymmetric lamina with principal moments
`(I/2,I/2,I)` and fixed CM. The observed position, velocity and acceleration track
an explicitly authored marker `(r cos theta,r sin theta,0)`, not a translating
CM. Its acceleration includes both tangential angular acceleration and
centripetal `-omega²*position`. Spatial axes rotate about +z.

The ideal torsion fiber remains linear for all supported authored angles, which
are unwrapped. There is no damping, hysteresis, plastic yield or angular stop.
`reference_angle=theta0*cos(f*t)+omega0*sin(f*t)/f`, f=sqrt(kappa/I). The
independent t=0.37 s fixture and fourth-order RK4 refinement are tested.

## Euler top and heavy top

IDs `classical.euler-top` and `classical.heavy-top`, version 1. Both use state
`[qw,qx,qy,qz,omega1,omega2,omega3]`. Quaternion q is scalar-first Hamilton,
active body-to-world. Body angular velocity is in rad/s. Initial attitude is
`Rz(yaw) Ry(pitch) Rx(roll)`, using the three authored angles. With positive
principal inertias `I1,I2,I3` [kg*m²], the common equations are

```
q' = (1/2) q ⊗ (0,omega_body)
L_body = diag(I1,I2,I3) omega_body
omega'_i = (tau_body - omega_body × L_body)_i / I_i
L_world = R(q) L_body
E_kinetic = (1/2) omega_body · L_body
```

The Euler top is torque-free, centered at the displayed origin. It has no
translational kinetic energy. Inertias must obey all three triangle inequalities
`I_i <= I_j+I_k`, which follow from a nonnegative mass distribution. Equality
allows a planar lamina; arbitrary positive triples alone are insufficient.

The heavy top has an ideal fixed frictionless pivot at world origin. Authored
mass m [kg], pivot-CM distance l [m] and gravity g [m/s²] produce

```
r_body = (0,0,l)
CM_world = R(q) r_body
F_gravity_world = (0,0,-m*g)
tau_body = r_body × R(q)^T F_gravity_world
E_potential = m*g*CM_world_z
```

Its authored inertias are **about the pivot**, with body e3 the pivot-CM axis;
`(I1-ml²,I2-ml²,I3)` must be nonnegative and obey all triangle inequalities.
This is the parallel-axis realizability check; it rejects unsupported mass/CM/
inertia combinations without silently adjusting any value. The model permits
asymmetric as well as symmetric realizable inertia. Initial +pitch about +y
tilts an initially upright +body e3 towards +world x. Gravity then produces
positive body y torque and destabilizes the upright orientation. Fixed pivot
reaction does no work; total linear momentum of the top alone is not conserved.
The observed torque/angular momentum use the pivot reference point.

Quaternion norm is not projected back into evolved state. `quaternion_norm`
records the actual norm. For geometric observations and heavy torque, a copied
quaternion is normalized while abs(norm-1)<=1e-3; a greater drift rejects the
candidate state/derivative with advice to refine dt/tolerance. The quaternion ODE
uses the original state. This is a bounded geometric interpretation, not a
norm-conserving integrator or proof of trajectory error. No mechanical-system
capability is advertised for this mixed quaternion/angular-velocity state;
Verlet/leapfrog/semi-implicit mechanical stepping are therefore unavailable.

`body_axis1/2/3_x/y/z` are dimensionless unit principal axes in world components.
`inertia_1/2/3` and six `inertia_xx/xy/xz/yy/yz/zz` channels are the diagonal and
world tensors about the corresponding CM or pivot. Spatial axis display length
is presentation only. Position/velocity/acceleration channels follow Euler-top
CM or heavy-top CM; the latter includes alpha×r + omega×(omega×r), rotated to
world. No physical geometry is derived in the UI.

Independent science fixtures exercise a symmetric free top's exact attitude and
world momentum, and a tilted heavy top's exact steady precession, including
nontrivial body torque and spin. An asymmetric top additionally has finite-time
step refinement, energy and world-momentum drift checks. These finite-horizon
bounds do not establish chaotic long-time identity or universal conservation.

## Boundaries and numerical limits

Metadata rejects NaN/infinity, wrong units/dimensions, missing/unrecognized
parameters and values outside authored bounds. Model methods validate finite
time/state and exact state/output lengths; nonfinite derivative/observation
results are errors. Evolved finite scalar coordinates need not stay within the
initial-condition input box. Large finite phases have no accuracy guarantee.
A rejected candidate must remain unaccepted by the runtime's transaction owner.

## References

- OpenStax, *University Physics Volume 1*, §§10–11 and 15, especially
  [11.1 Rolling Motion](https://openstax.org/books/university-physics-volume-1/pages/11-1-rolling-motion).
- Douglas Cline, *Variational Principles in Classical Mechanics*,
  [chapter 13 Rigid-body Rotation](https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Variational_Principles_in_Classical_Mechanics_(Cline)/13%3A_Rigid-body_Rotation),
  Euler equations, inertia tensor, torque-free rotation and heavy symmetric top.
- Goldstein, Poole and Safko, *Classical Mechanics*, 3rd ed., chapter 5,
  rigid-body equations, Euler rotations and heavy symmetric top.
- Hamilton quaternion kinematics used here are explicitly specified above;
  source conventions differ, so scalar order/frame/signs must be matched before
  copying a formula.
