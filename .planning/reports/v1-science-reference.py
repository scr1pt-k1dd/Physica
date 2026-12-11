#!/usr/bin/env python3
"""Independent reviewer calculations; Python standard library, no production imports.

Run from the repository root:
  python3 .planning/reports/v1-science-reference.py
Optional first argument selects an unintegrated numerics worktree for its tableau.
All trajectories below are simulated references, not measured data.
"""

import ast
import json
import re
import sys
from decimal import Decimal, localcontext
from fractions import Fraction
from pathlib import Path


def exact_ast(node):
    """Parse only arrays and exact arithmetic from the Rust tableau literals."""
    if isinstance(node, ast.List):
        return [exact_ast(item) for item in node.elts]
    if isinstance(node, ast.Constant):
        return Fraction(str(node.value))
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -exact_ast(node.operand)
    if isinstance(node, ast.BinOp):
        left, right = exact_ast(node.left), exact_ast(node.right)
        if isinstance(node.op, ast.Div):
            return left / right
        if isinstance(node.op, ast.Mult):
            return left * right
        if isinstance(node.op, ast.Add):
            return left + right
        if isinstance(node.op, ast.Sub):
            return left - right
    raise ValueError("unsupported tableau syntax")


def rooted_tree_check(numerics_root):
    source = (numerics_root / "crates/physica-integrators/src/adaptive.rs").read_text()

    def array(name):
        value = re.search(r"const " + name + r":.*?= (.*?);\n", source, re.S)
        if value is None:
            raise ValueError("tableau constant missing: " + name)
        value = value.group(1).replace("[0.0; 7]", "[0,0,0,0,0,0,0]")
        return exact_ast(ast.parse(value, mode="eval").body)

    a, c, b5, b4 = map(array, ["A", "C", "B5", "B4"])
    assert all(sum(row) == ci for row, ci in zip(a, c))
    assert sum(b5) == sum(b4) == 1
    trees = {1: [()]}

    def order(tree):
        return 1 + sum(map(order, tree))

    def gamma(tree):
        result = order(tree)
        for child in tree:
            result *= gamma(child)
        return result

    def weights(tree):
        result = [Fraction(1)] * 7
        for child in tree:
            child_weights = weights(child)
            result = [
                value * sum(aj * weight for aj, weight in zip(row, child_weights))
                for value, row in zip(result, a)
            ]
        return result

    results = []
    for n in range(2, 6):
        pool = [tree for k in range(1, n) for tree in trees[k]]
        trees[n] = []

        def fill(start, budget, children):
            if budget == 0:
                trees[n].append(tuple(children))
                return
            for index in range(start, len(pool)):
                child_order = order(pool[index])
                if child_order <= budget:
                    fill(index, budget - child_order, children + [pool[index]])

        fill(0, n - 1, [])
        for name, b in [("DP5", b5), ("embedded4", b4)]:
            passed = sum(
                sum(bi * wi for bi, wi in zip(b, weights(tree)))
                == Fraction(1, gamma(tree))
                for tree in trees[n]
            )
            results.append({"method": name, "order": n,
                            "passed": passed, "total": len(trees[n])})
            if name == "DP5" or n <= 4:
                assert passed == len(trees[n])
            else:
                assert passed < len(trees[n])
    return results


def double_pendulum_reference():
    """Symmetric Lagrange mass matrix, Gaussian elimination, decimal RK4.

    This uses neither the production acceleration formula nor Rust numerics.
    The finite-time extrapolation is an error estimate, not a rigorous bound.
    """
    d = Decimal
    with localcontext() as context:
        context.prec = 52

        def sin_cos(value):
            sine = sine_term = value
            cosine = cosine_term = d(1)
            squared = value * value
            for k in range(1, 120):
                sine_term = -sine_term * squared / d((2*k) * (2*k+1))
                cosine_term = -cosine_term * squared / d((2*k-1) * (2*k))
                next_sine, next_cosine = sine + sine_term, cosine + cosine_term
                if next_sine == sine and next_cosine == cosine:
                    return next_sine, next_cosine
                sine, cosine = next_sine, next_cosine
            raise ArithmeticError("trigonometric series did not converge")

        m1, m2, l1, l2, gravity = map(d, ["1.3", "0.7", "0.8", "1.2", "9.81"])

        def derivative(state):
            q1, q2, w1, w2 = state
            sd, cd = sin_cos(q1 - q2)
            aa = (m1+m2) * l1*l1
            ab = m2 * l1*l2 * cd
            bb = m2 * l2*l2
            r1 = -(m1+m2)*gravity*l1*sin_cos(q1)[0] - m2*l1*l2*w2*w2*sd
            r2 = -m2*gravity*l2*sin_cos(q2)[0] + m2*l1*l2*w1*w1*sd
            a2 = (r2 - ab*r1/aa) / (bb - ab*ab/aa)
            a1 = (r1 - ab*a2) / aa
            return [w1, w2, a1, a2]

        def integrate(step_count):
            h = d(1) / step_count
            state = list(map(d, ["1", "0.4", "0", "0"]))
            for _ in range(step_count):
                k1 = derivative(state)
                k2 = derivative([v+h*z/2 for v, z in zip(state, k1)])
                k3 = derivative([v+h*z/2 for v, z in zip(state, k2)])
                k4 = derivative([v+h*z for v, z in zip(state, k3)])
                state = [v+h*(a+2*b+2*c+e)/6
                         for v, a, b, c, e in zip(state, k1, k2, k3, k4)]
            return state

        counts = [1000, 2000, 4000]
        states = [integrate(n) for n in counts]
        differences = [max(abs(a-b) for a, b in zip(states[k], states[k+1]))
                       for k in [0, 1]]
        ratio = differences[0] / differences[1]
        assert 15 < ratio < 17
        return {
            "provenance": "simulated independent reference",
            "precision_decimal_digits": context.prec,
            "time_s": "1",
            "state_order": ["theta1_rad", "theta2_rad", "omega1_rad_s", "omega2_rad_s"],
            "parameters_SI": dict(zip(["m1", "m2", "l1", "l2", "g"],
                                      map(str, [m1, m2, l1, l2, gravity]))),
            "initial_state": ["1", "0.4", "0", "0"],
            "states": {str(n): list(map(str, y)) for n, y in zip(counts, states)},
            "refinement_ratio": str(ratio),
            "finest_Richardson_estimated_error": str(differences[1]/15),
            "Richardson_extrapolated_state": [str(b+(b-a)/15)
                                               for a, b in zip(states[1], states[2])],
        }


if __name__ == "__main__":
    repository = Path(__file__).resolve().parents[2]
    tableau_root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else repository
    print(json.dumps({"tableau": rooted_tree_check(tableau_root),
                      "double_pendulum": double_pendulum_reference()}, indent=2))
