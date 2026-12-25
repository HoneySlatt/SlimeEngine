// The trial's thin C layer over Jolt 5.7.0. Thrown away with the trial.
//
// It keeps, beside each body, what Jolt's own copy (`PhysicsSystem::SaveState`) leaves out: how the
// body was made, so that one removed since a copy is made again under its number, its kind and its
// pull, which Jolt counts as settings.
#include <cstdlib>
#include <Jolt/Jolt.h>
#include <Jolt/Core/Factory.h>
#include <Jolt/Core/JobSystemSingleThreaded.h>
#include <Jolt/Core/JobSystemThreadPool.h>
#include <Jolt/Core/TempAllocator.h>
#include <Jolt/Physics/Body/BodyCreationSettings.h>
#include <Jolt/Physics/Body/BodyLock.h>
#include <Jolt/Physics/Character/CharacterVirtual.h>
#include <Jolt/Physics/Collision/CastResult.h>
#include <Jolt/Physics/Collision/RayCast.h>
#include <Jolt/Physics/Collision/ShapeCast.h>
#include <Jolt/Physics/Collision/CollisionCollectorImpl.h>
#include <Jolt/Physics/Collision/GroupFilter.h>
#include <Jolt/Physics/Collision/Shape/BoxShape.h>
#include <Jolt/Physics/Collision/Shape/CapsuleShape.h>
#include <Jolt/Physics/Collision/Shape/MeshShape.h>
#include <Jolt/Physics/Collision/Shape/SphereShape.h>
#include <Jolt/Physics/Constraints/SixDOFConstraint.h>
#include <Jolt/Physics/PhysicsSettings.h>
#include <Jolt/Physics/PhysicsSystem.h>
#include <Jolt/Physics/StateRecorder.h>
#include <Jolt/RegisterTypes.h>
#include <cstring>
#include <mutex>
#include <thread>
#include <vector>

using namespace JPH;

namespace {

constexpr ObjectLayer STILL = 0, MOVING = 1;

struct Broad final : BroadPhaseLayerInterface {
    uint GetNumBroadPhaseLayers() const override { return 2; }
    BroadPhaseLayer GetBroadPhaseLayer(ObjectLayer l) const override { return BroadPhaseLayer(BroadPhaseLayer::Type(l)); }
};
struct VsBroad final : ObjectVsBroadPhaseLayerFilter {
    bool ShouldCollide(ObjectLayer a, BroadPhaseLayer b) const override { return a == MOVING || b == BroadPhaseLayer(1); }
};
struct Pairs final : ObjectLayerPairFilter {
    bool ShouldCollide(ObjectLayer a, ObjectLayer b) const override { return a == MOVING || b == MOVING; }
};
// Bodies of one team pass through each other: the parts of one jointed body.
struct Teams final : GroupFilter {
    bool CanCollide(const CollisionGroup &a, const CollisionGroup &b) const override { return a.GetGroupID() != b.GetGroupID(); }
};

Broad g_broad;
VsBroad g_vs_broad;
Pairs g_pairs;
Ref<Teams> g_teams;

struct Desc {
    double position[3];
    float rotation[4], linear[3], angular[3];
    float mass, friction, restitution, pull, linear_damping, angular_damping;
    uint32_t kind; // 0 fixed, 1 led, 2 loose
    uint32_t team; // 0 for none
    uint32_t can_sleep, fast, flat;
};

struct Rec {
    Desc desc;
    const Shape *shape = nullptr;
    bool alive = false;
};

// Reads a flat buffer.
struct Flat final : StateRecorder {
    const uint8_t *in = nullptr;
    size_t at = 0, size = 0;
    bool failed = false;
    void WriteBytes(const void *d, size_t n) override {
        (void)d; (void)n;
        failed = true;
    }
    void ReadBytes(void *d, size_t n) override {
        if (at + n > size) { failed = true; std::memset(d, 0, n); return; }
        std::memcpy(d, in + at, n);
        at += n;
    }
    bool IsEOF() const override { return at >= size; }
    bool IsFailed() const override { return failed; }
};

// Writes straight into the copy's own memory, and only counts once it is full.
struct Straight final : StateRecorder {
    uint8_t *to = nullptr, *end = nullptr;
    size_t at = 0;
    void WriteBytes(const void *d, size_t n) override {
        if (size_t(end - to) >= n) { std::memcpy(to, d, n); to += n; } else end = to;
        at += n;
    }
    void ReadBytes(void *, size_t) override {}
    bool IsEOF() const override { return true; }
    bool IsFailed() const override { return false; }
};

// Leaves out of a copy the bodies that nothing moves.
struct MovingOnly final : StateRecorderFilter {
    bool ShouldSaveBody(const Body &b) const override { return !b.IsStatic(); }
};

struct World {
    TempAllocatorImplWithMallocFallback temp{16 * 1024 * 1024};
    JobSystem *jobs = nullptr;
    PhysicsSystem system;
    std::vector<Rec> bodies;
    std::vector<Ref<SixDOFConstraint>> joints;
    // What Jolt leaves out, kept up to date: alive, kind, pull, 6 bytes a body.
    std::vector<uint8_t> side;
    void note(uint32_t id) {
        if (side.size() < bodies.size() * 6) side.resize(bodies.size() * 6);
        const Rec &r = bodies[id];
        side[6 * id] = r.alive; side[6 * id + 1] = uint8_t(r.desc.kind);
        std::memcpy(&side[6 * id + 2], &r.desc.pull, 4);
    }
    ~World() { delete jobs; }
};

RVec3 place(const double *p) { return RVec3(Real(p[0]), Real(p[1]), Real(p[2])); }

EMotionType motion(uint32_t kind) {
    return kind == 0 ? EMotionType::Static : kind == 1 ? EMotionType::Kinematic : EMotionType::Dynamic;
}

void make(World *w, uint32_t id) {
    Rec &r = w->bodies[id];
    const Desc &d = r.desc;
    BodyCreationSettings s(r.shape, place(d.position),
                           Quat(d.rotation[0], d.rotation[1], d.rotation[2], d.rotation[3]), motion(d.kind),
                           d.kind == 0 ? STILL : MOVING);
    s.mLinearVelocity = Vec3(d.linear[0], d.linear[1], d.linear[2]);
    s.mAngularVelocity = Vec3(d.angular[0], d.angular[1], d.angular[2]);
    s.mFriction = d.friction;
    s.mRestitution = d.restitution;
    s.mGravityFactor = d.pull;
    s.mLinearDamping = d.linear_damping;
    s.mAngularDamping = d.angular_damping;
    s.mAllowSleeping = d.can_sleep != 0;
    s.mMaxLinearVelocity = 1.0e5f;
    s.mMotionQuality = d.fast ? EMotionQuality::LinearCast : EMotionQuality::Discrete;
    if (d.flat) s.mAllowedDOFs = EAllowedDOFs::Plane2D;
    if (d.team) s.mCollisionGroup = CollisionGroup(g_teams, d.team, 0);
    if (d.kind != 0 && d.mass > 0) {
        s.mOverrideMassProperties = EOverrideMassProperties::CalculateInertia;
        s.mMassPropertiesOverride.mMass = d.mass;
    }
    BodyInterface &b = w->system.GetBodyInterfaceNoLock();
    BodyID bid(id, 0);
    Body *body = b.CreateBodyWithID(bid, s);
    JPH_ASSERT(body);
    (void)body;
    b.AddBody(bid, d.kind == 0 ? EActivation::DontActivate : EActivation::Activate);
    r.alive = true;
    w->note(id);
}

void unmake(World *w, uint32_t id) {
    BodyInterface &b = w->system.GetBodyInterfaceNoLock();
    BodyID bid(id, 0);
    b.RemoveBody(bid);
    b.DestroyBody(bid);
    w->bodies[id].alive = false;
    w->note(id);
}

} // namespace

// Before anything of Jolt's, a shape included.
void begin() {
    static std::once_flag once;
    std::call_once(once, [] {
        RegisterDefaultAllocator();
        Factory::sInstance = new Factory();
        RegisterTypes();
        g_teams = new Teams();
    });
}

extern "C" {

World *jw_new(uint32_t max_bodies, uint32_t threads, const float *gravity) {
    begin();
    World *w = new World();
    if (threads <= 1) w->jobs = new JobSystemSingleThreaded(cMaxPhysicsJobs);
    else w->jobs = new JobSystemThreadPool(cMaxPhysicsJobs, cMaxPhysicsBarriers, int(threads) - 1);
    uint32_t pairs = std::max(1024u, std::min(max_bodies * 8, 262144u));
    w->system.Init(max_bodies, 0, pairs, pairs / 2, g_broad, g_vs_broad, g_pairs);
    w->system.SetGravity(Vec3(gravity[0], gravity[1], gravity[2]));
    return w;
}
void jw_free(World *w) {
    for (auto &j : w->joints) if (j) w->system.RemoveConstraint(j);
    w->joints.clear();
    for (uint32_t i = 0; i < w->bodies.size(); i++) if (w->bodies[i].alive) unmake(w, i);
    delete w;
}

const Shape *js_ball(float r) { begin(); Shape *s = new SphereShape(r); s->AddRef(); return s; }
const Shape *js_box(const float *h) {
    begin();
    float least = std::min(h[0], std::min(h[1], h[2]));
    Shape *s = new BoxShape(Vec3(h[0], h[1], h[2]), std::min(cDefaultConvexRadius, 0.2f * least));
    s->AddRef();
    return s;
}
const Shape *js_capsule(float half, float r) { begin(); Shape *s = new CapsuleShape(half, r); s->AddRef(); return s; }
const Shape *js_mesh(const float *v, uint32_t nv, const uint32_t *t, uint32_t nt) {
    begin();
    VertexList vs; IndexedTriangleList ts;
    for (uint32_t i = 0; i < nv; i++) vs.push_back(Float3(v[3 * i], v[3 * i + 1], v[3 * i + 2]));
    for (uint32_t i = 0; i < nt; i++) ts.push_back(IndexedTriangle(t[3 * i], t[3 * i + 1], t[3 * i + 2], 0));
    MeshShapeSettings settings(vs, ts);
    auto result = settings.Create();
    if (result.HasError()) return nullptr;
    const Shape *s = result.Get();
    s->AddRef();
    return s;
}
void js_free(const Shape *s) { s->Release(); }

void jw_add(World *w, uint32_t id, const Desc *d, const Shape *shape) {
    if (w->bodies.size() <= id) w->bodies.resize(id + 1);
    w->bodies[id].desc = *d;
    w->bodies[id].shape = shape;
    make(w, id);
}
void jw_remove(World *w, uint32_t id) { unmake(w, id); }
void jw_settle(World *w) { w->system.OptimizeBroadPhase(); }
void jw_step(World *w, float dt) {
    // An error says that contacts were dropped for want of room: the trial would measure another world.
    if (w->system.Update(dt, 1, &w->temp, w->jobs) != EPhysicsUpdateError::None) std::abort();
}

// Position, rotation, linear and angular velocity, and whether it is awake.
int jw_get(const World *w, uint32_t id, double *p, float *r) {
    const Body *b = w->system.GetBodyLockInterfaceNoLock().TryGetBody(BodyID(id, 0));
    if (!b) return -1;
    RVec3 at = b->GetPosition();
    p[0] = at.GetX(); p[1] = at.GetY(); p[2] = at.GetZ();
    Quat q = b->GetRotation();
    r[0] = q.GetX(); r[1] = q.GetY(); r[2] = q.GetZ(); r[3] = q.GetW();
    Vec3 l = b->IsStatic() ? Vec3::sZero() : b->GetLinearVelocity(), a = b->IsStatic() ? Vec3::sZero() : b->GetAngularVelocity();
    for (int i = 0; i < 3; i++) { r[4 + i] = l[i]; r[7 + i] = a[i]; }
    return b->IsActive() ? 1 : 0;
}
void jw_set_pose(World *w, uint32_t id, const double *p, const float *q) {
    w->system.GetBodyInterfaceNoLock().SetPositionAndRotation(BodyID(id, 0), place(p), Quat(q[0], q[1], q[2], q[3]), EActivation::Activate);
}
void jw_set_velocity(World *w, uint32_t id, const float *l, const float *a) {
    w->system.GetBodyInterfaceNoLock().SetLinearAndAngularVelocity(BodyID(id, 0), Vec3(l[0], l[1], l[2]), Vec3(a[0], a[1], a[2]));
}
void jw_lead(World *w, uint32_t id, const double *p, const float *q, float dt) {
    w->system.GetBodyInterfaceNoLock().MoveKinematic(BodyID(id, 0), place(p), Quat(q[0], q[1], q[2], q[3]), dt);
}
void jw_set_kind(World *w, uint32_t id, uint32_t kind) {
    w->bodies[id].desc.kind = kind;
    w->note(id);
    w->system.GetBodyInterfaceNoLock().SetMotionType(BodyID(id, 0), motion(kind), EActivation::Activate);
}
void jw_set_pull(World *w, uint32_t id, float pull) {
    w->bodies[id].desc.pull = pull;
    w->note(id);
    w->system.GetBodyInterfaceNoLock().SetGravityFactor(BodyID(id, 0), pull);
}
void jw_push(World *w, uint32_t id, const float *f, const float *t) {
    w->system.GetBodyInterfaceNoLock().AddForceAndTorque(BodyID(id, 0), Vec3(f[0], f[1], f[2]), Vec3(t[0], t[1], t[2]));
}

struct Skip final : BodyFilter {
    BodyID id;
    bool still_only;
    bool ShouldCollide(const BodyID &b) const override { return b != id; }
    bool ShouldCollideLocked(const Body &b) const override { return !still_only || b.IsStatic(); }
};
// The distance along `to`, a fraction of it, the normal, and the body; -1 for nothing.
int64_t jw_ray(const World *w, const double *from, const float *to, uint32_t skip, uint32_t still_only, float *hit) {
    RRayCast ray{place(from), Vec3(to[0], to[1], to[2])};
    RayCastResult result;
    Skip filter;
    filter.id = BodyID(skip & 0x7fffff, 0);
    filter.still_only = still_only != 0;
    const NarrowPhaseQuery &q = w->system.GetNarrowPhaseQueryNoLock();
    bool found = still_only ? q.CastRay(ray, result, SpecifiedBroadPhaseLayerFilter(BroadPhaseLayer(0)), {}, filter)
                            : q.CastRay(ray, result, {}, {}, filter);
    if (!found) return -1;
    const Body *b = w->system.GetBodyLockInterfaceNoLock().TryGetBody(result.mBodyID);
    Vec3 n = b->GetWorldSpaceSurfaceNormal(result.mSubShapeID2, ray.GetPointOnRay(result.mFraction));
    hit[0] = result.mFraction; hit[1] = n.GetX(); hit[2] = n.GetY(); hit[3] = n.GetZ();
    return result.mBodyID.GetIndex();
}

// How much of `to` a shape goes before it touches something; all of it, 1, when nothing is met.
float jw_cast(const World *w, const Shape *shape, const double *from, const float *to, uint32_t skip) {
    RShapeCast cast = RShapeCast::sFromWorldTransform(shape, Vec3::sOne(), RMat44::sTranslation(place(from)), Vec3(to[0], to[1], to[2]));
    ClosestHitCollisionCollector<CastShapeCollector> hit;
    Skip filter;
    filter.id = BodyID(skip & 0x7fffff, 0);
    filter.still_only = false;
    w->system.GetNarrowPhaseQueryNoLock().CastShape(cast, ShapeCastSettings(), place(from), hit, {}, {}, filter);
    return hit.HadHit() ? hit.mHit.mFraction : 1.0f;
}

// A joint of six motors between frames of two bodies; its place held rigidly unless `soft`.
uint32_t jw_joint(World *w, uint32_t a, uint32_t b, const float *at_a, const float *at_b, uint32_t soft) {
    SixDOFConstraintSettings s;
    s.mSpace = EConstraintSpace::LocalToBodyCOM;
    s.mPosition1 = RVec3(at_a[0], at_a[1], at_a[2]);
    s.mPosition2 = RVec3(at_b[0], at_b[1], at_b[2]);
    for (int i = 0; i < 3; i++) {
        if (!soft) s.MakeFixedAxis(SixDOFConstraintSettings::EAxis(i));
        else s.MakeFreeAxis(SixDOFConstraintSettings::EAxis(i));
    }
    for (int i = 3; i < 6; i++) s.MakeFreeAxis(SixDOFConstraintSettings::EAxis(i));
    // Each joint its own rank: the order in which they are solved is then told, not found.
    s.mConstraintPriority = uint32(w->joints.size());
    BodyLockInterfaceNoLock const &l = w->system.GetBodyLockInterfaceNoLock();
    Ref<SixDOFConstraint> c = static_cast<SixDOFConstraint *>(s.Create(*l.TryGetBody(BodyID(a, 0)), *l.TryGetBody(BodyID(b, 0))));
    w->system.AddConstraint(c);
    w->joints.push_back(c);
    return uint32_t(w->joints.size() - 1);
}
// `hz` 0 turns its motors off. `spin` is the target's own speed, in the second body's frame.
void jw_joint_lead(World *w, uint32_t j, const float *q, const float *spin, float hz, float damping, float force, float torque, uint32_t soft) {
    SixDOFConstraint *c = w->joints[j];
    for (int i = soft ? 0 : 3; i < 6; i++) {
        auto axis = SixDOFConstraint::EAxis(i);
        MotorSettings &m = c->GetMotorSettings(axis);
        if (hz > 0) m.mSpringSettings = SpringSettings(ESpringMode::FrequencyAndDamping, hz, damping);
        if (i < 3) m.SetForceLimit(force); else m.SetTorqueLimit(torque);
    }
    for (int i = soft ? 0 : 3; i < 6; i++) c->SetMotorState(SixDOFConstraint::EAxis(i), hz <= 0 ? EMotorState::Off : i < 3 ? EMotorState::Position : EMotorState::PositionAndVelocity);
    c->SetTargetOrientationCS(Quat(q[0], q[1], q[2], q[3]));
    c->SetTargetAngularVelocityCS(Vec3(spin[0], spin[1], spin[2]));
}

// The copy: what Jolt keeps, then what it leaves out.
uint64_t jw_save(World *w, uint8_t *out, uint64_t room, uint32_t moving_only) {
    Straight f;
    f.to = out;
    f.end = out + room;
    MovingOnly filter;
    w->system.SaveState(f, EStateRecorderState::All, moving_only ? &filter : nullptr);
    uint64_t body = f.at;
    uint32_t n = uint32_t(w->bodies.size());
    f.WriteBytes(&n, 4);
    f.WriteBytes(w->side.data(), 6ull * n);
    f.WriteBytes(&body, 8);
    return f.at;
}
int jw_restore(World *w, const uint8_t *in, uint64_t size) {
    uint64_t at;
    std::memcpy(&at, in + size - 8, 8);
    uint32_t n;
    std::memcpy(&n, in + at, 4);
    const uint8_t *side = in + at + 4;
    // First the same bodies as in the copy, under the same numbers: Jolt refuses otherwise.
    for (uint32_t i = 0; i < w->bodies.size(); i++) {
        bool was = i < n && side[6 * i];
        if (w->bodies[i].alive && !was) unmake(w, i);
        if (!w->bodies[i].alive && was) make(w, i);
        if (was) {
            uint32_t kind = side[6 * i + 1];
            float pull;
            std::memcpy(&pull, side + 6 * i + 2, 4);
            if (kind != w->bodies[i].desc.kind) jw_set_kind(w, i, kind);
            if (pull != w->bodies[i].desc.pull) jw_set_pull(w, i, pull);
        }
    }
    w->bodies.resize(n);
    w->side.resize(6ull * n);
    Flat f;
    f.in = in;
    f.size = at;
    return w->system.RestoreState(f) && !f.failed;
}

// A walker: a capsule that Jolt moves by casts, no body of the solver's.
CharacterVirtual *jc_new(World *w, const double *p, float half, float radius) {
    CharacterVirtualSettings s;
    s.mShape = new CapsuleShape(half, radius);
    s.mSupportingVolume = Plane(Vec3::sAxisY(), -half);
    auto *c = new CharacterVirtual(&s, place(p), Quat::sIdentity(), 0, &w->system);
    c->AddRef();
    return c;
}
void jc_free(CharacterVirtual *c) { c->Release(); }
void jc_step(World *w, CharacterVirtual *c, const float *walk, float dt) {
    c->UpdateGroundVelocity();
    Vec3 v = c->GetGroundVelocity() * (c->IsSupported() ? 1.0f : 0.0f) + Vec3(walk[0], walk[1], walk[2]);
    if (c->IsSupported()) v += w->system.GetGravity() * dt;
    else v = Vec3(v.GetX(), c->GetLinearVelocity().GetY(), v.GetZ()) + w->system.GetGravity() * dt;
    c->SetLinearVelocity(v);
    CharacterVirtual::ExtendedUpdateSettings u;
    c->ExtendedUpdate(dt, w->system.GetGravity(), u, w->system.GetDefaultBroadPhaseLayerFilter(MOVING), w->system.GetDefaultLayerFilter(MOVING), {}, {}, w->temp);
}
void jc_get(const CharacterVirtual *c, double *p) {
    RVec3 at = c->GetPosition();
    p[0] = at.GetX(); p[1] = at.GetY(); p[2] = at.GetZ();
}

uint32_t jw_double() { return sizeof(Real) == 8; }
}
