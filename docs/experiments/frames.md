# Rotating frames

Both experiments use SI state `[x,y,vx,vy]`, local right-handed x/y axes and +z
normal to the plane. Positive frame rotation is counterclockwise from +z. All
readings are simulated. Initial velocities are relative to the rotating frame.
Mass only scales forces/energies; it does not alter acceleration. Units are m,
s, kg, radians; angular rates are rad/s. No exact numerical invariant claim.

## Free particle on rotating platform

For constant Ω and an inertial origin, x''=2Ωy'+Ω²x, y''=-2Ωx'+Ω²y. There is no
physical force; the reported force is mass times apparent rotating acceleration.
Exact comparison: r(t)=R(-Ωt)[r0+(v0+Ω×r0)t]. Velocity follows by differentiating.
Inertial-position and inertial-kinetic-energy channels distinguish the straight
inertial motion from the curved local track. Rotating energy is
m(|v|²-Ω²|r|²)/2, not physical inertial kinetic energy. No fictitious walls or
contact with a platform are modelled. Cartesian axes in the view are rotating.

## Local linear Foucault pendulum

Let w=Ωplanet sin(latitude), ω0²=g/L. Equations are x''=-ω0²x+2wy',
y''=-ω0²y-2wx'. For z=x+iy, z=e^(-iwt)[z0 cos(νt)+(z'0+iwz0)sin(νt)/ν],
ν=sqrt(ω0²+w²). Reference channels solve this linear approximation exactly;
they are not a reference for the full spherical pendulum. The slow plane rotates
at -w, clockwise in the northern hemisphere, and does not precess at the equator.
Energy m(|v|²+ω0²|r|²)/2 is an invariant of these exact gyroscopic equations.

The model neglects horizontal planetary rotation, centrifugal/curvature effects,
large angles and damping. Initial sqrt(|r0|²+|v0|²/ω0²) <=0.1 L and Ωplanet<=0.1ω0
are enforced. Metadata permits changing the planet rate for visible idealized
precession; the default is Earth's 7.292115e-5 rad/s. Reported acceleration/force
are in the rotating local frame, not inertial tension/gravity vector breakdown.

## References and verification

Rotating-frame derivation: Fitzpatrick, *Newtonian Dynamics*, rotating reference
frames, https://farside.ph.utexas.edu/teaching/336k/Newtonhtml/node72.html .
Linear Foucault solution: https://en.wikipedia.org/wiki/Foucault_pendulum#Theory .
Tests compare finite-time integration with exact transforms/complex solution,
check fourth-order refinement, hemisphere/equator signs, energy error budgets,
invalid dimensions/time/nonfinite states and small-angle domain rejection.
Independent review is recorded separately; implementer tests are not that review.
