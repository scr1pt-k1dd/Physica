#!/usr/bin/env python3
"""Independent 0.4 analytical fixtures. Standard library only; no Physica imports.

References: Goldstein/Poole/Safko, Classical Mechanics 3e, chs. 3–5;
Murray/Dermott, Solar System Dynamics, ch. 3. All values below are simulated SI
fixtures, not measured data. Outputs are useful only for the stated frames,
initial conditions and finite times. This checker does not execute Rust models.
"""
from __future__ import annotations
import argparse
import cmath
import json
import math
from decimal import Decimal, localcontext
from pathlib import Path


def dot(a, b):
    return sum(x*y for x,y in zip(a,b))


def cross(a,b):
    return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]


def add(a,b):
    return [x+y for x,y in zip(a,b)]


def mul(c,a):
    return [c*x for x in a]


def norm(a):
    return math.sqrt(dot(a,a))


def qmul(q,r):
    a,v=q[0],q[1:];b,w=r[0],r[1:]
    return [a*b-dot(v,w), *add(add(mul(a,w),mul(b,v)),cross(v,w))]


def axis_quaternion(axis,angle):
    u=mul(1/norm(axis),axis)
    return [math.cos(angle/2),*mul(math.sin(angle/2),u)]


def rotate(q,v):
    return qmul(qmul(q,[0,*v]),[q[0],*mul(-1,q[1:])])[1:]


def rotate2(angle,v):
    c,s=math.cos(angle),math.sin(angle)
    return [c*v[0]-s*v[1],s*v[0]+c*v[1]]


def close(actual,expected,tolerance=1e-11):
    assert len(actual)==len(expected)
    assert max(abs(a-b) for a,b in zip(actual,expected))<=tolerance,(actual,expected,tolerance)


def exact_platform(t,q0,v0,omega):
    inertial_v=[v0[0]-omega*q0[1],v0[1]+omega*q0[0]]
    q=rotate2(-omega*t,add(q0,mul(t,inertial_v)))
    vi=rotate2(-omega*t,inertial_v)
    v=[vi[0]+omega*q[1],vi[1]-omega*q[0]]
    a=[2*omega*v[1]+omega**2*q[0],-2*omega*v[0]+omega**2*q[1]]
    return q+v,a


def exact_foucault(t,z0,v0,omega0,omega_z):
    nu=math.hypot(omega0,omega_z)
    c,s=math.cos(nu*t),math.sin(nu*t)
    b=(v0+1j*omega_z*z0)/nu
    inside=z0*c+b*s
    z=cmath.exp(-1j*omega_z*t)*inside
    v=cmath.exp(-1j*omega_z*t)*(-1j*omega_z*inside-nu*z0*s+nu*b*c)
    return [z.real,z.imag,v.real,v.imag]


def independent_fixtures():
    fixtures={"provenance":"simulated analytical/reference data", "frame":"right-handed SI; +z up; scalar-first active body-to-world Hamilton quaternions"}
    # No-slip mechanics: eliminate f between mg sin(a)-f=ma and fr=I*a/r.
    g,m,r,beta,alpha,mu_s=9.81,2.0,0.4,0.5,0.35,0.4
    acceleration=g*math.sin(alpha)/(1+beta)
    friction=m*g*math.sin(alpha)*beta/(1+beta)
    minimum_mu=beta*math.tan(alpha)/(1+beta)
    assert friction<=mu_s*m*g*math.cos(alpha)
    close([m*g*math.sin(alpha)-friction],[m*acceleration])
    close([friction*r],[beta*m*r*r*acceleration/r])
    fixtures['rolling']={"mass":m,"radius":r,"beta":beta,"slope":alpha,"gravity":g,"acceleration":acceleration,"friction":friction,"minimum_static_friction":minimum_mu,"state_at_0.7_from_rest":[.5*acceleration*.7**2,acceleration*.7]}
    inertia,kappa,theta0,w0,t=0.7,1.9,0.4,-0.2,0.37
    frequency=math.sqrt(kappa/inertia)
    theta=theta0*math.cos(frequency*t)+w0/frequency*math.sin(frequency*t)
    omega=-theta0*frequency*math.sin(frequency*t)+w0*math.cos(frequency*t)
    fixtures['torsion']={"inertia":inertia,"stiffness":kappa,"theta0":theta0,"omega0":w0,"time":t,"state":[theta,omega],"energy":.5*inertia*w0*w0+.5*kappa*theta0*theta0}
    # Torque-free symmetric top: exact rotations about constant world L then body e3.
    i1,i3,w_trans,w3,t=2.0,3.0,0.4,1.2,0.37
    momentum=[i1*w_trans,0,i3*w3]
    q=qmul(axis_quaternion(momentum,norm(momentum)/i1*t),axis_quaternion([0,0,1],(1-i3/i1)*w3*t))
    rate=(i3-i1)/i1*w3
    body_w=[w_trans*math.cos(rate*t),w_trans*math.sin(rate*t),w3]
    close(rotate(q,[i1*body_w[0],i1*body_w[1],i3*body_w[2]]),momentum)
    close([norm(q)],[1])
    fixtures['symmetric_free_top']={"inertias":[i1,i1,i3],"initial_quaternion":[1,0,0,0],"initial_body_omega":[w_trans,0,w3],"time":t,"quaternion":q,"body_omega":body_w,"world_angular_momentum":momentum}
    # World tensor via independently multiplied Euler rotation matrices.
    roll,pitch,yaw=.4,-.3,.7
    cr,sr,cp,sp,cy,sy=math.cos(roll),math.sin(roll),math.cos(pitch),math.sin(pitch),math.cos(yaw),math.sin(yaw)
    matrix=[[cy*cp,cy*sp*sr-sy*cr,cy*sp*cr+sy*sr],
            [sy*cp,sy*sp*sr+cy*cr,sy*sp*cr-cy*sr],[-sp,cp*sr,cp*cr]]
    principal=[2.,3.,4.]
    tensor=[[sum(principal[k]*matrix[i][k]*matrix[j][k] for k in range(3)) for j in range(3)] for i in range(3)]
    fixtures['world_inertia_tensor']={"roll_pitch_yaw":[roll,pitch,yaw],"principal_inertias":principal,"world_tensor":tensor}
    # Heavy symmetric top exact steady precession, COM +l e3 from the pivot.
    theta,precession,i1,i3,m,g,l,t=.6,.7,2.0,1.0,1.0,9.81,.3,.37
    axial_w=(m*g*l+i1*precession**2*math.cos(theta))/(i3*precession)
    spin=axial_w-precession*math.cos(theta)
    q0=axis_quaternion([0,1,0],theta)
    q=qmul(qmul(axis_quaternion([0,0,1],precession*t),q0),axis_quaternion([0,0,1],spin*t))
    w=[-precession*math.sin(theta)*math.cos(spin*t),precession*math.sin(theta)*math.sin(spin*t),axial_w]
    wdot=[precession*math.sin(theta)*spin*math.sin(spin*t),precession*math.sin(theta)*spin*math.cos(spin*t),0]
    gravity_body=rotate([q[0],*mul(-1,q[1:])],[0,0,-m*g])
    torque=cross([0,0,l],gravity_body)
    euler=add(mul(-1,cross(w,[i1*w[0],i1*w[1],i3*w[2]])),torque)
    close(euler,[i1*wdot[0],i1*wdot[1],i3*wdot[2]])
    fixtures['steady_heavy_top']={"inertias":[i1,i1,i3],"mass":m,"gravity":g,"com_distance":l,"initial_quaternion":q0,"initial_body_omega":[-precession*math.sin(theta),0,axial_w],"precession_rate":precession,"body_spin_rate":spin,"time":t,"quaternion":q,"body_omega":w,"body_torque":torque}
    # Relative circular two-body orbit with exact Cartesian ephemeris.
    mu,r,t=3.7,2.3,.37
    n=math.sqrt(mu/r**3)
    fixtures['kepler_circle']={"mu":mu,"radius":r,"time":t,"state":[r*math.cos(n*t),r*math.sin(n*t),-r*n*math.sin(n*t),r*n*math.cos(n*t)],"period":2*math.pi/n,"specific_energy":-mu/(2*r)}
    # Hyperbola at pericentre. e=1+r*v_inf²/mu; deflection independent of time.
    mu,rp,v_inf=5.0,1.7,0.9
    e=1+rp*v_inf**2/mu
    vp=math.sqrt(v_inf*v_inf+2*mu/rp)
    h=rp*vp
    deflection=2*math.asin(1/e)
    close([e],[math.sqrt(1+v_inf*v_inf*h*h/(mu*mu))])
    fixtures['scattering']={"mu":mu,"pericentre":rp,"infinity_speed":v_inf,"initial_state":[rp,0,0,vp],"eccentricity":e,"deflection_angle":deflection,"impact_parameter":h/v_inf,"specific_energy":v_inf*v_inf/2}
    # Separate 50-digit Newton solution of hyperbolic Kepler's equation at t=.37.
    # Production uses bounded f64 bisection; neither its values nor helpers are imported.
    with localcontext() as context:
        context.prec=50
        dmu,drp,dvinf,dt=map(Decimal,['5','1.7','.9','.37'])
        da=dmu/(dvinf*dvinf);de=1+drp/da;db=(de*de-1).sqrt()
        dn=(dmu/(da**3)).sqrt();mean=dn*dt
        h=mean/(de-1)
        for _ in range(30):
            sh=(h.exp()-(-h).exp())/2;ch=(h.exp()+(-h).exp())/2
            h-=(de*sh-h-mean)/(de*ch-1)
        sh=(h.exp()-(-h).exp())/2;ch=(h.exp()+(-h).exp())/2
        rate=dn/(de*ch-1)
        reference=[da*(de-ch),da*db*sh,-da*sh*rate,da*db*ch*rate]
        assert abs(de*sh-h-mean)<Decimal('1e-47')
        fixtures['scattering']['time']=float(dt)
        fixtures['scattering']['relative_state']=[float(x) for x in reference]

    # Arbitrary-mass equilateral Lagrange solution. Pair separations = side.
    gravity,masses,side=0.2,[2.0,3.0,4.0],2.7
    raw=[[0,0,0],[side,0,0],[side/2,math.sqrt(3)*side/2,0]]
    center=[sum(m*q[k] for m,q in zip(masses,raw))/sum(masses) for k in range(3)]
    pos=[add(q,mul(-1,center)) for q in raw]
    n=math.sqrt(gravity*sum(masses)/side**3)
    vel=[[-n*q[1],n*q[0],0] for q in pos]
    acc=[]
    for i in range(3):
        a=[0.,0.,0.]
        for j in range(3):
            if i!=j:
                d=add(pos[j],mul(-1,pos[i]));a=add(a,mul(gravity*masses[j]/norm(d)**3,d))
        close(a,mul(-n*n,pos[i]));acc.append(a)
    close([sum(m*a[k] for m,a in zip(masses,acc)) for k in range(3)],[0,0,0])
    fixtures['three_body_equilateral']={"G":gravity,"masses":masses,"side":side,"positions":pos,"velocities":vel,"accelerations":acc,"angular_rate":n}
    # L4 equilibrium with dimensional Jacobi, barycentric rotating frame.
    gravity,m1,m2,separation=.2,2.0,3.0,2.7
    mass_ratio=m2/(m1+m2);n=math.sqrt(gravity*(m1+m2)/separation**3)
    q=[separation*(.5-mass_ratio),separation*math.sqrt(3)/2]
    primaries=[[-mass_ratio*separation,0],[(1-mass_ratio)*separation,0]]
    acc=mul(n*n,q)
    for mass,p in zip([m1,m2],primaries):
        d=add(p,mul(-1,q));acc=add(acc,mul(gravity*mass/norm(d)**3,d))
    close(acc,[0,0])
    c=gravity*(m1+m2)/separation*(3-mass_ratio+mass_ratio**2)
    fixtures['restricted_L4']={"G":gravity,"primary_masses":[m1,m2],"separation":separation,"angular_rate":n,"state":[*q,0,0],"jacobi_m2_per_s2":c}
    pq0,pv0,w,t=[.4,-.2],[.3,.5],.7,.37
    state,a=exact_platform(t,pq0,pv0,w)
    fixtures['rotating_platform']={"omega":w,"q0":pq0,"v0":pv0,"time":t,"state":state,"acceleration":a}
    z0,zv0,w0,wz,t=1+.2j,.1-.3j,2.,.15,.37
    fixtures['foucault']={"omega0":w0,"omega_z":wz,"q0":[z0.real,z0.imag],"v0":[zv0.real,zv0.imag],"time":t,"state":exact_foucault(t,z0,zv0,w0,wz),"signed_precession_rate":-wz}
    # Frame identities checked by direct finite differences of exact velocities.
    h=1e-4
    fp=exact_platform(t+h,pq0,pv0,w)[0];fm=exact_platform(t-h,pq0,pv0,w)[0]
    close([(fp[2+i]-fm[2+i])/(2*h) for i in range(2)],a,1e-8)
    s=fixtures['foucault']['state'];expected=[-w0*w0*s[0]+2*wz*s[3],-w0*w0*s[1]-2*wz*s[2]]
    fp=exact_foucault(t+h,z0,zv0,w0,wz);fm=exact_foucault(t-h,z0,zv0,w0,wz)
    close([(fp[2+i]-fm[2+i])/(2*h) for i in range(2)],expected,5e-8)
    return fixtures


def decimal_heavy_default():
    """Separate high-precision finite-time ODE reference; not an exact solution.

    Fixed pivot, m=1,g=9.81,l=.4,I=(.3,.3,.1), q0=Ry(.4), w0=(.1,.2,20).
    Quaternion products transform gravity instead of production rotation columns.
    Two finer-step runs quantify this reference's own discretization error.
    """
    with localcontext() as context:
        context.prec=40
        zero=Decimal(0);half=Decimal('.5');length=Decimal('.4')
        inertia=list(map(Decimal,['.3','.3','.1']))
        angle=Decimal('.2');term=Decimal(1);cosine=term
        for k in range(1,30):
            term*=-angle*angle/Decimal((2*k-1)*(2*k));cosine+=term
        term=angle;sine=term
        for k in range(1,30):
            term*=-angle*angle/Decimal(2*k*(2*k+1));sine+=term
        initial=[cosine,zero,sine,zero,*map(Decimal,['.1','.2','20'])]
        def rhs(state):
            q=state[:4];w=state[4:];qnorm=sum(x*x for x in q).sqrt()
            qn=[x/qnorm for x in q]
            force=qmul(qmul([qn[0],*mul(-1,qn[1:])],[zero,zero,zero,Decimal('-9.81')]),qn)[1:]
            torque=cross([zero,zero,length],force)
            momentum=[i*x for i,x in zip(inertia,w)]
            gyro=cross(w,momentum)
            wd=[(t-g)/i for t,g,i in zip(torque,gyro,inertia)]
            return mul(half,qmul(q,[zero,*w]))+wd
        runs={}
        for steps in [20000,40000]:
            step=Decimal(10)/steps;state=initial[:]
            for _ in range(steps):
                k1=rhs(state);k2=rhs(add(state,mul(half*step,k1)))
                k3=rhs(add(state,mul(half*step,k2)));k4=rhs(add(state,mul(step,k3)))
                state=[v+step*(a+2*b+2*c+d)/6 for v,a,b,c,d in zip(state,k1,k2,k3,k4)]
            runs[str(steps)]={"dt_s":str(step),"state":[str(x) for x in state],"quaternion_norm":str(sum(x*x for x in state[:4]).sqrt())}
        coarse=list(map(Decimal,runs['20000']['state']));fine=list(map(Decimal,runs['40000']['state']))
        difference=max(abs(a-b) for a,b in zip(coarse,fine))
        assert difference<Decimal('6e-9'),difference
        return {"provenance":"simulated separate 40-digit RK4 reference; finite-step, not exact", "time_s":10,"parameters":{"inertias":[.3,.3,.1],"mass":1,"gravity":9.81,"length":.4,"pitch":.4,"body_omega":[.1,.2,20]},"runs":runs,"maximum_step_refinement_difference":str(difference)}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--heavy-default", action="store_true", help="also generate the separate 40-digit 10s heavy-top reference")
    args=parser.parse_args()
    values=independent_fixtures()
    destination=Path(__file__).with_name('v04-science-fixtures.json')
    destination.write_text(json.dumps(values,indent=2)+'\n')
    print(f'Independent analytical identities passed; {len(values)-2} simulated SI fixture groups written to {destination.name}')
    if args.heavy_default:
        output=decimal_heavy_default()
        destination=Path(__file__).with_name('v04-heavy-reference.json')
        destination.write_text(json.dumps(output,indent=2)+'\n')
        print(f'Separate 40-digit 10s heavy reference passed refinement: {output["maximum_step_refinement_difference"]}')


if __name__=='__main__':
    main()
