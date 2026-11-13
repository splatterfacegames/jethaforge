//! Path-fill triangulation (`packages/viewports/src/triangulatePath.ts`).
//!
//! The TypeScript version triangulates with three.js
//! `ShapeUtils.triangulateShape`, which runs mapbox/earcut 3.0.2. [`earcut`]
//! is a line-by-line port of that version so the triangles (and their order)
//! match the React viewport.

use super::math2d::{inside, validate_paths};
use super::pick::validate_mesh;
use super::types::{
    MeshColor, MeshDescriptor, MeshIndices, PathDescriptor, Point2D, Result, ViewportError,
};
use std::cmp::Ordering;

// ---------------------------------------------------------------- earcut 3.0.2

type NodeId = usize;

#[derive(Debug, Clone)]
struct Node {
    /// Vertex index in the coordinate array.
    i: usize,
    x: f64,
    y: f64,
    prev: NodeId,
    next: NodeId,
    /// z-order curve value.
    z: i32,
    prev_z: Option<NodeId>,
    next_z: Option<NodeId>,
    steiner: bool,
}

struct Earcut {
    nodes: Vec<Node>,
    triangles: Vec<usize>,
}

/// JS truthiness of a number.
fn truthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

fn signed_area(data: &[f64], start: usize, end: usize) -> f64 {
    let mut sum = 0.0;
    let mut j = end - 2;
    let mut i = start;
    while i < end {
        sum += (data[j] - data[i]) * (data[i + 1] + data[j + 1]);
        j = i;
        i += 2;
    }
    sum
}

#[allow(clippy::too_many_arguments)]
fn point_in_triangle(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
    px: f64,
    py: f64,
) -> bool {
    (cx - px) * (ay - py) >= (ax - px) * (cy - py)
        && (ax - px) * (by - py) >= (bx - px) * (ay - py)
        && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}

#[allow(clippy::too_many_arguments)]
fn point_in_triangle_except_first(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
    px: f64,
    py: f64,
) -> bool {
    !(ax == px && ay == py) && point_in_triangle(ax, ay, bx, by, cx, cy, px, py)
}

fn z_order(x: f64, y: f64, min_x: f64, min_y: f64, inv_size: f64) -> i32 {
    let mut x = ((x - min_x) * inv_size) as i32;
    let mut y = ((y - min_y) * inv_size) as i32;
    x = (x | (x << 8)) & 0x00FF00FF;
    x = (x | (x << 4)) & 0x0F0F0F0F;
    x = (x | (x << 2)) & 0x33333333;
    x = (x | (x << 1)) & 0x55555555;
    y = (y | (y << 8)) & 0x00FF00FF;
    y = (y | (y << 4)) & 0x0F0F0F0F;
    y = (y | (y << 2)) & 0x33333333;
    y = (y | (y << 1)) & 0x55555555;
    x | (y << 1)
}

fn sign(value: f64) -> i8 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

impl Earcut {
    fn n(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }
    fn next(&self, id: NodeId) -> NodeId {
        self.nodes[id].next
    }
    fn prev(&self, id: NodeId) -> NodeId {
        self.nodes[id].prev
    }

    fn area(&self, p: NodeId, q: NodeId, r: NodeId) -> f64 {
        let (p, q, r) = (self.n(p), self.n(q), self.n(r));
        (q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
    }
    fn equals(&self, a: NodeId, b: NodeId) -> bool {
        let (a, b) = (self.n(a), self.n(b));
        a.x == b.x && a.y == b.y
    }

    fn create_node(&mut self, i: usize, x: f64, y: f64) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node {
            i,
            x,
            y,
            prev: id,
            next: id,
            z: 0,
            prev_z: None,
            next_z: None,
            steiner: false,
        });
        id
    }

    fn insert_node(&mut self, i: usize, x: f64, y: f64, last: Option<NodeId>) -> NodeId {
        let p = self.create_node(i, x, y);
        if let Some(last) = last {
            let last_next = self.next(last);
            self.nodes[p].next = last_next;
            self.nodes[p].prev = last;
            self.nodes[last_next].prev = p;
            self.nodes[last].next = p;
        }
        p
    }

    fn remove_node(&mut self, p: NodeId) {
        let Node {
            prev,
            next,
            prev_z,
            next_z,
            ..
        } = self.nodes[p];
        self.nodes[next].prev = prev;
        self.nodes[prev].next = next;
        if let Some(pz) = prev_z {
            self.nodes[pz].next_z = next_z;
        }
        if let Some(nz) = next_z {
            self.nodes[nz].prev_z = prev_z;
        }
    }

    /// Circular doubly linked list from polygon points in the given winding.
    fn linked_list(
        &mut self,
        data: &[f64],
        start: usize,
        end: usize,
        clockwise: bool,
    ) -> Option<NodeId> {
        let mut last = None;
        if start >= end {
            return None;
        }
        if clockwise == (signed_area(data, start, end) > 0.0) {
            for i in (start..end).step_by(2) {
                last = Some(self.insert_node(i / 2, data[i], data[i + 1], last));
            }
        } else {
            for i in (start..end).step_by(2).rev() {
                last = Some(self.insert_node(i / 2, data[i], data[i + 1], last));
            }
        }
        if let Some(l) = last
            && self.equals(l, self.next(l))
        {
            self.remove_node(l);
            last = Some(self.next(l));
        }
        last
    }

    /// Eliminates collinear or duplicate points.
    fn filter_points(&mut self, start: Option<NodeId>, end: Option<NodeId>) -> Option<NodeId> {
        let start = start?;
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let mut again = false;
            let next = self.next(p);
            if !self.n(p).steiner
                && (self.equals(p, next) || self.area(self.prev(p), p, next) == 0.0)
            {
                self.remove_node(p);
                p = self.prev(p);
                end = p;
                if p == self.next(p) {
                    break;
                }
                again = true;
            } else {
                p = next;
            }
            if !(again || p != end) {
                break;
            }
        }
        Some(end)
    }

    /// Main ear slicing loop.
    fn earcut_linked(
        &mut self,
        ear: Option<NodeId>,
        min_x: f64,
        min_y: f64,
        inv_size: f64,
        pass: u8,
    ) {
        let Some(mut ear) = ear else { return };
        if pass == 0 && truthy(inv_size) {
            self.index_curve(ear, min_x, min_y, inv_size);
        }
        let mut stop = ear;
        while self.prev(ear) != self.next(ear) {
            let prev = self.prev(ear);
            let next = self.next(ear);
            let is_ear = if truthy(inv_size) {
                self.is_ear_hashed(ear, min_x, min_y, inv_size)
            } else {
                self.is_ear(ear)
            };
            if is_ear {
                self.triangles
                    .extend([self.n(prev).i, self.n(ear).i, self.n(next).i]);
                self.remove_node(ear);
                // Skipping the next vertex leads to fewer sliver triangles.
                ear = self.next(next);
                stop = ear;
                continue;
            }
            ear = next;
            if ear == stop {
                match pass {
                    0 => {
                        let filtered = self.filter_points(Some(ear), None);
                        self.earcut_linked(filtered, min_x, min_y, inv_size, 1);
                    }
                    1 => {
                        let filtered = self.filter_points(Some(ear), None);
                        let cured = filtered.and_then(|start| self.cure_local_intersections(start));
                        self.earcut_linked(cured, min_x, min_y, inv_size, 2);
                    }
                    2 => self.split_earcut(ear, min_x, min_y, inv_size),
                    _ => {}
                }
                break;
            }
        }
    }

    fn is_ear(&self, ear: NodeId) -> bool {
        let (a, b, c) = (self.prev(ear), ear, self.next(ear));
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (an, bn, cn) = (self.n(a), self.n(b), self.n(c));
        let (ax, bx, cx, ay, by, cy) = (an.x, bn.x, cn.x, an.y, bn.y, cn.y);
        let (x0, y0) = (ax.min(bx).min(cx), ay.min(by).min(cy));
        let (x1, y1) = (ax.max(bx).max(cx), ay.max(by).max(cy));
        let mut p = self.next(c);
        while p != a {
            let pn = self.n(p);
            if pn.x >= x0
                && pn.x <= x1
                && pn.y >= y0
                && pn.y <= y1
                && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, pn.x, pn.y)
                && self.area(self.prev(p), p, self.next(p)) >= 0.0
            {
                return false;
            }
            p = self.next(p);
        }
        true
    }

    fn is_ear_hashed(&self, ear: NodeId, min_x: f64, min_y: f64, inv_size: f64) -> bool {
        let (a, b, c) = (self.prev(ear), ear, self.next(ear));
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (an, bn, cn) = (self.n(a), self.n(b), self.n(c));
        let (ax, bx, cx, ay, by, cy) = (an.x, bn.x, cn.x, an.y, bn.y, cn.y);
        let (x0, y0) = (ax.min(bx).min(cx), ay.min(by).min(cy));
        let (x1, y1) = (ax.max(bx).max(cx), ay.max(by).max(cy));
        let min_z = z_order(x0, y0, min_x, min_y, inv_size);
        let max_z = z_order(x1, y1, min_x, min_y, inv_size);
        let blocks = |p: NodeId| {
            let pn = self.n(p);
            pn.x >= x0
                && pn.x <= x1
                && pn.y >= y0
                && pn.y <= y1
                && p != a
                && p != c
                && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, pn.x, pn.y)
                && self.area(self.prev(p), p, self.next(p)) >= 0.0
        };
        let mut p = self.n(ear).prev_z;
        let mut n = self.n(ear).next_z;
        // Look for points inside the triangle in both directions.
        while let (Some(pp), Some(nn)) = (p, n) {
            if !(self.n(pp).z >= min_z && self.n(nn).z <= max_z) {
                break;
            }
            if blocks(pp) {
                return false;
            }
            p = self.n(pp).prev_z;
            if blocks(nn) {
                return false;
            }
            n = self.n(nn).next_z;
        }
        // Remaining points in decreasing z-order.
        while let Some(pp) = p {
            if self.n(pp).z < min_z {
                break;
            }
            if blocks(pp) {
                return false;
            }
            p = self.n(pp).prev_z;
        }
        // Remaining points in increasing z-order.
        while let Some(nn) = n {
            if self.n(nn).z > max_z {
                break;
            }
            if blocks(nn) {
                return false;
            }
            n = self.n(nn).next_z;
        }
        true
    }

    /// Cures small local self-intersections.
    fn cure_local_intersections(&mut self, start: NodeId) -> Option<NodeId> {
        let mut start = start;
        let mut p = start;
        loop {
            let a = self.prev(p);
            let b = self.next(self.next(p));
            if !self.equals(a, b)
                && self.intersects(a, p, self.next(p), b)
                && self.locally_inside(a, b)
                && self.locally_inside(b, a)
            {
                self.triangles
                    .extend([self.n(a).i, self.n(p).i, self.n(b).i]);
                self.remove_node(p);
                let next = self.next(p);
                self.remove_node(next);
                p = b;
                start = b;
            }
            p = self.next(p);
            if p == start {
                break;
            }
        }
        self.filter_points(Some(p), None)
    }

    /// Splits the polygon in two along a valid diagonal and triangulates
    /// each half.
    fn split_earcut(&mut self, start: NodeId, min_x: f64, min_y: f64, inv_size: f64) {
        let mut a = start;
        loop {
            let mut b = self.next(self.next(a));
            while b != self.prev(a) {
                if self.n(a).i != self.n(b).i && self.is_valid_diagonal(a, b) {
                    let c = self.split_polygon(a, b);
                    let a2 = self.filter_points(Some(a), Some(self.next(a)));
                    let c2 = self.filter_points(Some(c), Some(self.next(c)));
                    self.earcut_linked(a2, min_x, min_y, inv_size, 0);
                    self.earcut_linked(c2, min_x, min_y, inv_size, 0);
                    return;
                }
                b = self.next(b);
            }
            a = self.next(a);
            if a == start {
                break;
            }
        }
    }

    /// Links every hole into the outer loop.
    fn eliminate_holes(
        &mut self,
        data: &[f64],
        hole_indices: &[usize],
        mut outer: NodeId,
    ) -> NodeId {
        let mut queue = Vec::new();
        for (index, &hole) in hole_indices.iter().enumerate() {
            let start = hole * 2;
            let end = hole_indices
                .get(index + 1)
                .map_or(data.len(), |next| next * 2);
            let Some(list) = self.linked_list(data, start, end, false) else {
                continue;
            };
            if list == self.next(list) {
                self.nodes[list].steiner = true;
            }
            queue.push(self.get_leftmost(list));
        }
        queue.sort_by(|&a, &b| {
            self.compare_xy_slope(a, b)
                .partial_cmp(&0.0)
                .unwrap_or(Ordering::Equal)
        });
        for hole in queue {
            outer = self.eliminate_hole(hole, outer);
        }
        outer
    }

    fn compare_xy_slope(&self, a: NodeId, b: NodeId) -> f64 {
        let (an, bn) = (self.n(a), self.n(b));
        let mut result = an.x - bn.x;
        // When the leftmost points of two holes meet at a vertex, sort them
        // counterclockwise so the bridge is the shared point.
        if result == 0.0 {
            result = an.y - bn.y;
            if result == 0.0 {
                let (a_next, b_next) = (self.n(an.next), self.n(bn.next));
                let a_slope = (a_next.y - an.y) / (a_next.x - an.x);
                let b_slope = (b_next.y - bn.y) / (b_next.x - bn.x);
                result = a_slope - b_slope;
            }
        }
        result
    }

    fn eliminate_hole(&mut self, hole: NodeId, outer: NodeId) -> NodeId {
        let Some(bridge) = self.find_hole_bridge(hole, outer) else {
            return outer;
        };
        let bridge_reverse = self.split_polygon(bridge, hole);
        self.filter_points(Some(bridge_reverse), Some(self.next(bridge_reverse)));
        self.filter_points(Some(bridge), Some(self.next(bridge)))
            .expect("bridge node")
    }

    /// David Eberly's hole-bridge search.
    fn find_hole_bridge(&self, hole: NodeId, outer: NodeId) -> Option<NodeId> {
        let mut p = outer;
        let (hx, hy) = (self.n(hole).x, self.n(hole).y);
        let mut qx = f64::NEG_INFINITY;
        let mut m: Option<NodeId> = None;
        if self.equals(hole, p) {
            return Some(p);
        }
        loop {
            let next = self.next(p);
            let (pn, nn) = (self.n(p), self.n(next));
            if self.equals(hole, next) {
                return Some(next);
            } else if hy <= pn.y && hy >= nn.y && nn.y != pn.y {
                let x = pn.x + (hy - pn.y) * (nn.x - pn.x) / (nn.y - pn.y);
                if x <= hx && x > qx {
                    qx = x;
                    m = Some(if pn.x < nn.x { p } else { next });
                    if x == hx {
                        return m;
                    }
                }
            }
            p = next;
            if p == outer {
                break;
            }
        }
        let mut m = m?;
        let stop = m;
        let (mx, my) = (self.n(m).x, self.n(m).y);
        let mut tan_min = f64::INFINITY;
        p = m;
        loop {
            let pn = self.n(p);
            if hx >= pn.x
                && pn.x >= mx
                && hx != pn.x
                && point_in_triangle(
                    if hy < my { hx } else { qx },
                    hy,
                    mx,
                    my,
                    if hy < my { qx } else { hx },
                    hy,
                    pn.x,
                    pn.y,
                )
            {
                let tan = (hy - pn.y).abs() / (hx - pn.x);
                let mn = self.n(m);
                if self.locally_inside(p, hole)
                    && (tan < tan_min
                        || (tan == tan_min
                            && (pn.x > mn.x
                                || (pn.x == mn.x && self.sector_contains_sector(m, p)))))
                {
                    m = p;
                    tan_min = tan;
                }
            }
            p = self.next(p);
            if p == stop {
                break;
            }
        }
        Some(m)
    }

    fn sector_contains_sector(&self, m: NodeId, p: NodeId) -> bool {
        self.area(self.prev(m), m, self.prev(p)) < 0.0
            && self.area(self.next(p), m, self.next(m)) < 0.0
    }

    fn index_curve(&mut self, start: NodeId, min_x: f64, min_y: f64, inv_size: f64) {
        let mut p = start;
        loop {
            if self.nodes[p].z == 0 {
                self.nodes[p].z = z_order(self.nodes[p].x, self.nodes[p].y, min_x, min_y, inv_size);
            }
            self.nodes[p].prev_z = Some(self.prev(p));
            self.nodes[p].next_z = Some(self.next(p));
            p = self.next(p);
            if p == start {
                break;
            }
        }
        let tail = self.nodes[p].prev_z.expect("linked");
        self.nodes[tail].next_z = None;
        self.nodes[p].prev_z = None;
        self.sort_linked(p);
    }

    /// Simon Tatham's linked-list merge sort on z.
    fn sort_linked(&mut self, list: NodeId) {
        let mut list = Some(list);
        let mut in_size = 1;
        loop {
            let mut p = list;
            list = None;
            let mut tail: Option<NodeId> = None;
            let mut num_merges = 0;
            while let Some(start) = p {
                num_merges += 1;
                let mut q = Some(start);
                let mut p_size = 0;
                for _ in 0..in_size {
                    p_size += 1;
                    q = q.and_then(|id| self.nodes[id].next_z);
                    if q.is_none() {
                        break;
                    }
                }
                let mut q_size = in_size;
                while p_size > 0 || (q_size > 0 && q.is_some()) {
                    let e;
                    if p_size != 0
                        && (q_size == 0
                            || q.is_none()
                            || self.nodes[p.expect("p")].z <= self.nodes[q.expect("q")].z)
                    {
                        e = p.expect("p");
                        p = self.nodes[e].next_z;
                        p_size -= 1;
                    } else {
                        e = q.expect("q");
                        q = self.nodes[e].next_z;
                        q_size -= 1;
                    }
                    match tail {
                        Some(t) => self.nodes[t].next_z = Some(e),
                        None => list = Some(e),
                    }
                    self.nodes[e].prev_z = tail;
                    tail = Some(e);
                }
                p = q;
            }
            if let Some(t) = tail {
                self.nodes[t].next_z = None;
            }
            in_size *= 2;
            if num_merges <= 1 {
                break;
            }
        }
    }

    fn get_leftmost(&self, start: NodeId) -> NodeId {
        let mut p = start;
        let mut leftmost = start;
        loop {
            let (pn, ln) = (self.n(p), self.n(leftmost));
            if pn.x < ln.x || (pn.x == ln.x && pn.y < ln.y) {
                leftmost = p;
            }
            p = self.next(p);
            if p == start {
                break;
            }
        }
        leftmost
    }

    /// Whether a diagonal lies in the polygon interior.
    fn is_valid_diagonal(&self, a: NodeId, b: NodeId) -> bool {
        let (an, bn) = (self.n(a), self.n(b));
        self.n(an.next).i != bn.i
            && self.n(an.prev).i != bn.i
            && !self.intersects_polygon(a, b)
            && ((self.locally_inside(a, b)
                && self.locally_inside(b, a)
                && self.middle_inside(a, b)
                && (truthy(self.area(an.prev, a, bn.prev)) || truthy(self.area(a, bn.prev, b))))
                || (self.equals(a, b)
                    && self.area(an.prev, a, an.next) > 0.0
                    && self.area(bn.prev, b, bn.next) > 0.0))
    }

    fn on_segment(&self, p: NodeId, q: NodeId, r: NodeId) -> bool {
        let (p, q, r) = (self.n(p), self.n(q), self.n(r));
        q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
    }

    fn intersects(&self, p1: NodeId, q1: NodeId, p2: NodeId, q2: NodeId) -> bool {
        let o1 = sign(self.area(p1, q1, p2));
        let o2 = sign(self.area(p1, q1, q2));
        let o3 = sign(self.area(p2, q2, p1));
        let o4 = sign(self.area(p2, q2, q1));
        (o1 != o2 && o3 != o4)
            || (o1 == 0 && self.on_segment(p1, p2, q1))
            || (o2 == 0 && self.on_segment(p1, q2, q1))
            || (o3 == 0 && self.on_segment(p2, p1, q2))
            || (o4 == 0 && self.on_segment(p2, q1, q2))
    }

    fn intersects_polygon(&self, a: NodeId, b: NodeId) -> bool {
        let (ai, bi) = (self.n(a).i, self.n(b).i);
        let mut p = a;
        loop {
            let next = self.next(p);
            let (pi, ni) = (self.n(p).i, self.n(next).i);
            if pi != ai && ni != ai && pi != bi && ni != bi && self.intersects(p, next, a, b) {
                return true;
            }
            p = next;
            if p == a {
                return false;
            }
        }
    }

    fn locally_inside(&self, a: NodeId, b: NodeId) -> bool {
        let (prev, next) = (self.prev(a), self.next(a));
        if self.area(prev, a, next) < 0.0 {
            self.area(a, b, next) >= 0.0 && self.area(a, prev, b) >= 0.0
        } else {
            self.area(a, b, prev) < 0.0 || self.area(a, next, b) < 0.0
        }
    }

    fn middle_inside(&self, a: NodeId, b: NodeId) -> bool {
        let mut p = a;
        let mut inside = false;
        let px = (self.n(a).x + self.n(b).x) / 2.0;
        let py = (self.n(a).y + self.n(b).y) / 2.0;
        loop {
            let (pn, nn) = (self.n(p), self.n(self.next(p)));
            if ((pn.y > py) != (nn.y > py))
                && nn.y != pn.y
                && (px < (nn.x - pn.x) * (py - pn.y) / (nn.y - pn.y) + pn.x)
            {
                inside = !inside;
            }
            p = self.next(p);
            if p == a {
                return inside;
            }
        }
    }

    /// Links two vertices with a bridge: splits a ring in two, or merges a
    /// hole into the outer ring.
    fn split_polygon(&mut self, a: NodeId, b: NodeId) -> NodeId {
        let (ai, ax, ay) = (self.n(a).i, self.n(a).x, self.n(a).y);
        let (bi, bx, by) = (self.n(b).i, self.n(b).x, self.n(b).y);
        let a2 = self.create_node(ai, ax, ay);
        let b2 = self.create_node(bi, bx, by);
        let an = self.next(a);
        let bp = self.prev(b);
        self.nodes[a].next = b;
        self.nodes[b].prev = a;
        self.nodes[a2].next = an;
        self.nodes[an].prev = a2;
        self.nodes[b2].next = a2;
        self.nodes[a2].prev = b2;
        self.nodes[bp].next = b2;
        self.nodes[b2].prev = bp;
        b2
    }
}

/// mapbox/earcut 3.0.2 for 2D `[x0, y0, x1, y1, ...]` data with holes
/// starting at the given vertex indices. Returns vertex-index triples.
pub fn earcut(data: &[f64], hole_indices: &[usize]) -> Vec<usize> {
    let mut state = Earcut {
        nodes: Vec::with_capacity(data.len() / 2 * 3 / 2),
        triangles: Vec::new(),
    };
    let outer_len = hole_indices.first().map_or(data.len(), |first| first * 2);
    let Some(mut outer) = state.linked_list(data, 0, outer_len, true) else {
        return Vec::new();
    };
    if state.next(outer) == state.prev(outer) {
        return Vec::new();
    }
    if !hole_indices.is_empty() {
        outer = state.eliminate_holes(data, hole_indices, outer);
    }
    let (mut min_x, mut min_y, mut inv_size) = (0.0, 0.0, 0.0);
    // Large shapes use a z-order curve hash; compute the bounding box.
    if data.len() > 80 * 2 {
        min_x = data[0];
        min_y = data[1];
        let (mut max_x, mut max_y) = (min_x, min_y);
        for i in (2..outer_len).step_by(2) {
            let (x, y) = (data[i], data[i + 1]);
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
        inv_size = (max_x - min_x).max(max_y - min_y);
        inv_size = if inv_size != 0.0 {
            32767.0 / inv_size
        } else {
            0.0
        };
    }
    state.earcut_linked(Some(outer), min_x, min_y, inv_size, 0);
    state.triangles
}

/// three.js `ShapeUtils.triangulateShape`: drops a repeated closing point
/// from each ring, then runs [`earcut`] on the contour followed by the holes.
/// Indices address the concatenated (deduplicated) rings.
pub fn triangulate_shape(contour: &[Point2D], holes: &[Vec<Point2D>]) -> Vec<[usize; 3]> {
    fn without_dup_end(points: &[Point2D]) -> &[Point2D] {
        match points {
            [first, .., last] if points.len() > 2 && first == last => &points[..points.len() - 1],
            _ => points,
        }
    }
    let mut vertices = Vec::new();
    let mut hole_indices = Vec::new();
    let contour = without_dup_end(contour);
    vertices.extend(contour.iter().flat_map(|p| [p.x, p.y]));
    let mut hole_index = contour.len();
    for hole in holes {
        let hole = without_dup_end(hole);
        hole_indices.push(hole_index);
        hole_index += hole.len();
        vertices.extend(hole.iter().flat_map(|p| [p.x, p.y]));
    }
    earcut(&vertices, &hole_indices).as_chunks::<3>().0.to_vec()
}

// ---------------------------------------------------------------- triangulatePath

fn cross(a: Point2D, b: Point2D, c: Point2D) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Fan area about the first vertex, avoiding cancellation for translated
/// outlines.
fn area(ring: &[Point2D]) -> f64 {
    let mut sum = 0.0;
    for i in 1..ring.len().saturating_sub(1) {
        sum += cross(ring[0], ring[i], ring[i + 1]);
    }
    sum / 2.0
}

fn on_segment(a: Point2D, b: Point2D, point: Point2D) -> bool {
    cross(a, b, point) == 0.0
        && point.x >= a.x.min(b.x)
        && point.x <= a.x.max(b.x)
        && point.y >= a.y.min(b.y)
        && point.y <= a.y.max(b.y)
}

fn intersects(a: Point2D, b: Point2D, c: Point2D, d: Point2D) -> bool {
    let (ab_c, ab_d, cd_a, cd_b) = (
        cross(a, b, c),
        cross(a, b, d),
        cross(c, d, a),
        cross(c, d, b),
    );
    (((ab_c > 0.0 && ab_d < 0.0) || (ab_c < 0.0 && ab_d > 0.0))
        && ((cd_a > 0.0 && cd_b < 0.0) || (cd_a < 0.0 && cd_b > 0.0)))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

/// `Math.fround`.
fn fround(value: f64) -> f64 {
    value as f32 as f64
}

/// Copies a ring at Float32 precision (what reaches the GPU) and validates it.
fn copy_ring(points: &[Point2D], fail: &dyn Fn(&str) -> ViewportError) -> Result<Vec<Point2D>> {
    let repeated_end = points.len() > 1 && points[0] == points[points.len() - 1];
    let source = if repeated_end {
        &points[..points.len() - 1]
    } else {
        points
    };
    let ring: Vec<Point2D> = source
        .iter()
        .map(|p| Point2D::new(fround(p.x), fround(p.y)))
        .collect();
    let n = ring.len();
    if n < 3 {
        return Err(fail("each ring needs at least three distinct vertices"));
    }
    for i in 0..n {
        if !ring[i].x.is_finite() || !ring[i].y.is_finite() {
            return Err(fail("coordinates exceed Float32 range"));
        }
        if ring[i] == ring[(i + 1) % n] {
            return Err(fail("ring has a zero-length edge at Float32 precision"));
        }
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if intersects(ring[i], ring[(i + 1) % n], ring[j], ring[(j + 1) % n]) {
                return Err(fail("rings must not self-intersect or touch themselves"));
            }
        }
        let (previous, next) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
        if cross(previous, ring[i], next) == 0.0
            && (on_segment(previous, ring[i], next) || on_segment(ring[i], next, previous))
        {
            return Err(fail("ring edges must not double back"));
        }
    }
    let ring_area = area(&ring);
    if !ring_area.is_finite() || ring_area == 0.0 {
        return Err(fail("rings must have nonzero area"));
    }
    Ok(ring)
}

/// Triangulates a simple closed polygon with disjoint interior holes into an
/// XY mesh facing +Z (counter-clockwise triangles, normals +Z). Vertices are
/// the outer ring followed by each hole, at Float32 precision. Topology
/// validation is quadratic, intended for tool-scale outlines. Fails on
/// invalid topology, degenerate rings, or geometry lost at Float32 precision.
pub fn triangulate_path(path: &PathDescriptor) -> Result<MeshDescriptor> {
    validate_paths(std::slice::from_ref(path))?;
    let fail = |message: &str| ViewportError::new(format!("Path {}: {message}", path.entity_id));
    if !path.closed {
        return Err(fail("triangulation requires a closed path"));
    }
    let contour = copy_ring(&path.points, &fail)?;
    let holes = path
        .holes
        .iter()
        .map(|hole| copy_ring(hole, &fail))
        .collect::<Result<Vec<_>>>()?;
    let rings: Vec<&[Point2D]> = std::iter::once(contour.as_slice())
        .chain(holes.iter().map(Vec::as_slice))
        .collect();
    for i in 0..rings.len() {
        for j in i + 1..rings.len() {
            let (a, b) = (rings[i], rings[j]);
            for ai in 0..a.len() {
                for bi in 0..b.len() {
                    if intersects(a[ai], a[(ai + 1) % a.len()], b[bi], b[(bi + 1) % b.len()]) {
                        return Err(fail("rings must not intersect or touch"));
                    }
                }
            }
            if i > 0 && (inside(b[0], a) || inside(a[0], b)) {
                return Err(fail("holes must not overlap or nest"));
            }
        }
    }
    if holes.iter().any(|hole| !inside(hole[0], &contour)) {
        return Err(fail("holes must lie inside the outer ring"));
    }
    let faces = triangulate_shape(&contour, &holes);
    let vertices: Vec<Point2D> = rings.concat();
    let positions: Vec<f32> = vertices
        .iter()
        .flat_map(|p| [p.x as f32, p.y as f32, 0.0])
        .collect();
    let normals: Vec<f32> = vertices.iter().flat_map(|_| [0.0, 0.0, 1.0]).collect();
    let mut indices = Vec::with_capacity(faces.len() * 3);
    let mut actual_area = 0.0;
    for [a, b, c] in faces.iter().copied() {
        let signed = cross(vertices[a], vertices[b], vertices[c]);
        if !signed.is_finite() || signed == 0.0 {
            return Err(fail("triangulation produced a degenerate triangle"));
        }
        indices.extend(if signed > 0.0 { [a, b, c] } else { [a, c, b] });
        actual_area += signed.abs() / 2.0;
    }
    let expected_area =
        area(&contour).abs() - holes.iter().map(|hole| area(hole).abs()).sum::<f64>();
    if expected_area <= 0.0
        || faces.is_empty()
        || (actual_area - expected_area).abs() > expected_area * 1e-6
    {
        return Err(fail("triangulation does not cover the polygon area"));
    }
    let indices = if vertices.len() <= 65536 {
        MeshIndices::U16(indices.into_iter().map(|i| i as u16).collect())
    } else {
        MeshIndices::U32(indices.into_iter().map(|i| i as u32).collect())
    };
    let result = MeshDescriptor {
        entity_id: path.entity_id.clone(),
        revision: path.revision.clone(),
        positions,
        indices: Some(indices),
        normals: Some(normals),
        visible: path.visible,
        color: path
            .fill
            .as_ref()
            .filter(|fill| fill.as_str() != "none" && !fill.is_empty())
            .map(|fill| MeshColor::Css(fill.clone())),
        ..Default::default()
    };
    validate_mesh(&result)?;
    Ok(result)
}

#[cfg(test)]
#[path = "triangulate_fixtures.rs"]
mod fixtures;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::pick::MeshScene;
    use crate::viewport::types::{Ray, Revision};
    use glam::Vec3;

    fn ring(coordinates: &[[f64; 2]]) -> Vec<Point2D> {
        coordinates
            .iter()
            .map(|&[x, y]| Point2D::new(x, y))
            .collect()
    }

    fn square() -> PathDescriptor {
        PathDescriptor {
            entity_id: "panel".into(),
            revision: 17.into(),
            closed: true,
            points: ring(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]),
            ..Default::default()
        }
    }

    fn triangle_area(mesh: &MeshDescriptor) -> f64 {
        let indices: Vec<u32> = mesh.indices.as_ref().unwrap().iter().collect();
        let pos = |i: u32, k: usize| mesh.positions[i as usize * 3 + k] as f64;
        let mut total = 0.0;
        for t in indices.as_chunks::<3>().0 {
            let (a, b, c) = (t[0], t[1], t[2]);
            let cross = (pos(b, 0) - pos(a, 0)) * (pos(c, 1) - pos(a, 1))
                - (pos(b, 1) - pos(a, 1)) * (pos(c, 0) - pos(a, 0));
            assert!(cross > 0.0, "triangles wind counter-clockwise");
            total += cross / 2.0;
        }
        total
    }

    fn down(x: f32, y: f32) -> Ray {
        Ray::new(Vec3::new(x, y, 5.0), Vec3::NEG_Z)
    }

    #[test]
    fn triangulates_a_concave_outline_without_filling_its_missing_corner() {
        let mesh = triangulate_path(&PathDescriptor {
            points: ring(&[
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 1.0],
                [1.0, 1.0],
                [1.0, 4.0],
                [0.0, 4.0],
            ]),
            ..square()
        })
        .unwrap();
        assert_eq!(triangle_area(&mesh), 7.0);
        assert_eq!(
            (mesh.entity_id.as_str(), &mesh.revision),
            ("panel", &Revision::Number(17.0))
        );
        validate_mesh(&mesh).unwrap();
        let mut scene = MeshScene::new();
        scene.update(&[mesh]).unwrap();
        assert_eq!(scene.pick(&down(2.0, 2.0)), None);
        let hit = scene.pick(&down(0.5, 2.0)).unwrap();
        assert_eq!(
            (hit.entity_id.as_str(), hit.revision),
            ("panel", Revision::Number(17.0))
        );
    }

    #[test]
    fn preserves_a_hole_exact_reference_and_input_coordinates_for_either_winding() {
        for reverse in [false, true] {
            let mut points = square().points;
            if reverse {
                points.reverse();
            }
            points.push(points[0]);
            let mut hole = ring(&[[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]]);
            hole.push(hole[0]);
            let path = PathDescriptor {
                points,
                holes: vec![hole],
                fill: Some("#abc123".into()),
                visible: false,
                ..square()
            };
            let before = path.clone();
            let mesh = triangulate_path(&path).unwrap();
            assert_eq!(triangle_area(&mesh), 84.0);
            assert_eq!(mesh.positions.len(), 24);
            assert_eq!(
                &mesh.positions[12..],
                &[3.0, 3.0, 0.0, 7.0, 3.0, 0.0, 7.0, 7.0, 0.0, 3.0, 7.0, 0.0]
            );
            assert_eq!(mesh.color, Some(MeshColor::Css("#abc123".into())));
            assert!(!mesh.visible);
            assert_eq!(
                (mesh.entity_id.as_str(), &mesh.revision),
                ("panel", &Revision::Number(17.0))
            );
            assert_eq!(path, before);
            assert!(
                mesh.normals
                    .as_ref()
                    .unwrap()
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .all(|n| *n == [0.0, 0.0, 1.0])
            );
            let mut scene = MeshScene::new();
            scene
                .update(&[MeshDescriptor {
                    visible: true,
                    ..mesh
                }])
                .unwrap();
            for x in [3.1, 4.0, 5.0, 6.0, 6.9] {
                for y in [3.1, 4.0, 5.0, 6.0, 6.9] {
                    assert_eq!(scene.pick(&down(x, y)), None, "({x}, {y}) is in the hole");
                }
            }
            assert_eq!(scene.pick(&down(1.0, 5.0)).unwrap().entity_id, "panel");
        }
    }

    #[test]
    fn rejects_open_nonfinite_degenerate_crossing_and_invalid_hole_topology() {
        let bad = [
            PathDescriptor {
                closed: false,
                ..square()
            },
            PathDescriptor {
                points: ring(&[[0.0, 0.0], [1.0, 0.0], [f64::NAN, 1.0]]),
                ..square()
            },
            PathDescriptor {
                points: ring(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]),
                ..square()
            },
            PathDescriptor {
                points: ring(&[[0.0, 0.0], [1.0, 0.0]]),
                ..square()
            },
            PathDescriptor {
                points: ring(&[[0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0]]),
                ..square()
            },
            PathDescriptor {
                holes: vec![ring(&[[20.0, 20.0], [21.0, 20.0], [21.0, 21.0]])],
                ..square()
            },
            PathDescriptor {
                holes: vec![ring(&[[0.0, 1.0], [2.0, 1.0], [2.0, 2.0]])],
                ..square()
            },
            PathDescriptor {
                holes: vec![
                    ring(&[[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]]),
                    ring(&[[3.0, 3.0], [4.0, 3.0], [4.0, 4.0]]),
                ],
                ..square()
            },
            PathDescriptor {
                points: ring(&[[1e40, 0.0], [0.0, 1.0], [1.0, 0.0]]),
                ..square()
            },
            PathDescriptor {
                points: ring(&[[1e10, 0.0], [1e10 + 1.0, 0.0], [1e10 + 1.0, 1.0]]),
                ..square()
            },
            PathDescriptor {
                points: ring(&[
                    [1e10, 0.0],
                    [1e10 + 2048.0, 0.0],
                    [1e10 + 2048.0, 100.0],
                    [1e10 + 1.0, 0.0],
                ]),
                ..square()
            },
        ];
        for path in &bad {
            assert!(triangulate_path(path).is_err(), "{:?}", path.points);
        }
    }

    #[test]
    fn uses_u16_indices_and_drops_none_fill() {
        let mesh = triangulate_path(&PathDescriptor {
            fill: Some("none".into()),
            ..square()
        })
        .unwrap();
        assert!(matches!(mesh.indices, Some(MeshIndices::U16(_))));
        assert_eq!(mesh.color, None);
        assert!(mesh.visible);
        assert_eq!(triangle_area(&mesh), 100.0);
    }

    #[test]
    fn earcut_matches_three_js_output() {
        for fixture in fixtures::FIXTURES {
            assert_eq!(
                earcut(fixture.data, fixture.holes),
                fixture.triangles,
                "{}",
                fixture.name
            );
        }
    }

    #[test]
    fn earcut_handles_degenerate_input() {
        assert!(earcut(&[], &[]).is_empty());
        assert!(earcut(&[0.0, 0.0, 1.0, 1.0], &[]).is_empty());
        assert_eq!(earcut(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], &[]).len(), 3);
    }
}
