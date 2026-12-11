# Classical mechanics experiments

These eight models are independent additions to the nonlinear pendulum and
single spring oscillator. All outputs are **simulated**. Internal quantities and
stored parameters use f64 SI units. The metadata in `mechanics.rs` carries model
IDs, equations, parameter units and ranges, state schema, assumptions and sources
to the UI. No physical calculation belongs in the renderer.

The state order is positions followed by velocities. A generalized coordinate
may be an absolute angle; radians remain dimensionless in SI. Cartesian axes are
right/up. Pendulum angles increase counterclockwise from vertically down. Time
is seconds from authored initial conditions. Observations include Cartesian
positions/velocities/accelerations of each mass and mechanical energy in joules.
Two-body channels use `position2_x`, `velocity2_x`, etc. Initial parameter bounds
are supported educational ranges, not material laws or an accuracy guarantee.

Projectile, linear drag, incline and Atwood expose corresponding
`reference_position_x`, `reference_velocity_x`, etc. for analytical comparison
at `t >= 0`, using the authored parameters and initial conditions at `t=0`.
Those channels describe the exact model solution independently of the supplied
numerical state; the UI does not compute them. For linear drag let `lambda=b/m`,
`phi=(1-exp(-lambda*t))/lambda` and `psi=(t-phi)/lambda`. Then
`x=x0+vx0*phi`, `y=y0+vy0*phi-g*psi`, `vx=vx0*exp(-lambda*t)` and
`vy=vy0*exp(-lambda*t)-g*phi`. Cancellation-safe series in `lambda*t` give
`phi -> t` and `psi -> t^2/2` as drag tends to zero. Reference channels retain
the same SI dimension/unit as the compared simulated quantity. Nonrepresentable
reference or physical output is a typed observation error.

| Model ID suffix | Equations and assumptions | Automated reference |
| --- | --- | --- |
| `projectile` | `r'=v`, `v'=(0,-g)`, uniform gravity, point particle. `E=m|v|²/2+mgy`. There is no ground or landing event; the trajectory continues below y=0. | Exact parabolic trajectory, constant mechanical energy. |
| `projectile-linear-drag` | `mv'=(0,-mg)-bv`. `b` is kg/s; no wind or buoyancy, constant empirical coefficient. Mechanical energy decreases at `-b|v|²`. | Closed exponential solution for both components; RK4 fourth-order refinement. |
| `projectile-quadratic-drag` | `mv'=(0,-mg)-c|v|v`. `c` is kg/m. No coefficient change with Reynolds number or altitude. Mechanical energy decreases at `-c|v|³`. | Vertical fall from rest: `vy=-vt tanh(gt/vt)`, `vt=√(mg/c)`, `y=y0-(m/c)ln cosh(gt/vt)`. |
| `inclined-plane` | Downhill coordinate `s`, `s''=g(sin α-μ cos α)`. Infinite straight incline; kinetic Coulomb friction. Require `tan α >= μ` and nonnegative downhill velocity. | Exact constant-acceleration trajectory and frictional work `μmg cos α Δs`. Invalid stopping-domain parameters rejected. |
| `atwood-machine` | `q''=(m1-m2)g/(m1+m2)`, q downward for mass 1. Massless frictionless pulley, massless inextensible string. `T=2m1m2g/(m1+m2)`, `U=(m2-m1)gq`. No rope-end event or pulley inertia. | Exact trajectory, tension, energy. |
| `double-pendulum` | Two unequal point masses and unequal massless rods; absolute angles, velocity-coupled Lagrange equations below. No hinge friction, rod inertia or collisions. | Mass-matrix residual, stable equilibrium, rod lengths, finite-time timestep refinement and bounded energy error. |
| `coupled-oscillators` | `m1 x1''=-(kl+kc)x1+kc x2`, `m2 x2''=kc x1-(kr+kc)x2`. Horizontal frictionless rail, three massless Hooke springs. Coordinates are displacements from equilibrium. Visual offsets ±0.75 m are schematic; there is no collision. | Symmetric/antisymmetric exact normal modes for equal masses and outer stiffness. |
| `elastic-contact` | `δ=max(0,r1+r2-(x2-x1))`, `F1=-kδ`, `F2=kδ`, `U=kδ²/2`, ordered centers `x1<x2`. Finite-duration linear elastic compression, not instantaneous rigid contact or a calibrated Hertz law. | Unequal-mass post-impact velocities, total momentum, mechanical energy. |

The inclined-plane model deliberately excludes stopping from uphill/downhill
motion, static friction and direction reversal. Those require event localization
or a differential-inclusion contact solver. It does not disguise a smoothed sign
function as exact stiction. A negative downhill velocity or an authored slope
that cannot sustain downhill sliding produces a typed error.

For the double pendulum, let `δ=θ1-θ2`, `wi=θi'`, `ai=θi''`. The acceleration
system is

```text
(m1+m2) l1 a1 + m2 l2 cos(δ) a2 = -(m1+m2)g sin(θ1) - m2 l2 w2² sin(δ)
          l1 cos(δ) a1 + l2 a2 = -g sin(θ2) + l1 w1² sin(δ).
```

The determinant divided by `l1*l2` is `m1+m2 sin² δ > 0`, avoiding an
artificial singularity at parallel rods. Mechanical energy is computed from the
Cartesian velocity of each point mass. Gravitational potential uses the downward
equilibrium as zero, evaluated with `1-cos θ = 2 sin²(θ/2)` to retain small-angle
precision. Standard velocity Verlet/leapfrog are unsuitable for these
velocity-coupled angular accelerations. No indefinite pointwise accuracy claim
is made for a chaotic trajectory.

Velocity-independent Cartesian/generalized accelerations occur in uniform
gravity, ideal Atwood, coupled springs and elastic contact. Drag and the double
pendulum need general ODE solvers. The downhill-only friction model also has
velocity/domain restrictions and must not receive a general symplecticity claim.

Contact must be resolved relative to
`omega_contact=sqrt(k*(1/m1+1/m2))`; the tests use a 0.0001 s RK4 step. Large steps
can miss the finite contact interval. Deep compression or excessive impact
energy can make ordered particle centers cross: the model rejects that state
instead of silently interpenetrating/swapping labels. No unconditional
conservation claim is made for the numerical approximation or arbitrary inputs.
This finite-compliance force is a continuous, piecewise-smooth ODE, including
the onset of overlap. It does not implement the unilateral constraints, velocity
impulses or event localization required for perfectly rigid contact.

Primary sources:

- OpenStax, *University Physics*, Vol. 1, §§4.3, 5.6, 6.2, 6.4 and 9.4:
  https://openstax.org/books/university-physics-volume-1
- Double-pendulum Lagrange derivation and coordinate convention:
  https://www.myphysicslab.com/pendulum/double-pendulum-en.html
- Tatum, *Classical Mechanics*, §17.3, coupled oscillations:
  https://phys.libretexts.org/Bookshelves/Classical_Mechanics/Classical_Mechanics_(Tatum)/17%3A_Vibrating_Systems/17.03%3A_Coupled_Oscillations

The tests are authored with the implementation. Independent scientific review
remains a separate gate; successful tests alone do not supply that review.
