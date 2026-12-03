//! A custom `AnimatableProperty` for one `f32` field of a driver component.
//!
//! Bevy's `animated_field!` needs `Reflect` and resolves the field by name at runtime (it can
//! panic on a typo). Here each animatable field is a small type implementing [`DriverField`], so
//! the access is plain Rust and the evaluator id is the field type's `TypeId`.

use std::any::TypeId;
use std::marker::PhantomData;

use bevy::animation::{
    AnimationEntityMut, AnimationEvaluationError, AnimationTargetId,
    animation_curves::{AnimatableCurve, AnimatableProperty, EvaluatorId},
};
use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::timeline::EasedTrack;

/// One animatable `f32` field of a driver component.
pub trait DriverField: Send + Sync + 'static {
    /// The component that holds the field.
    type Driver: Component<Mutability = Mutable>;
    /// The field itself.
    fn field(driver: &mut Self::Driver) -> &mut f32;
}

/// The `AnimatableProperty` of the field `F` (use with `AnimatableCurve`).
pub struct FieldChannel<F>(PhantomData<fn() -> F>);

impl<F> Default for FieldChannel<F> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<F> Clone for FieldChannel<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for FieldChannel<F> {}

impl<F: DriverField> AnimatableProperty for FieldChannel<F> {
    type Property = f32;

    fn get_mut<'a>(&self, entity: &'a mut AnimationEntityMut) -> Result<&'a mut f32, AnimationEvaluationError> {
        let driver = entity
            .get_mut::<F::Driver>()
            .ok_or_else(|| AnimationEvaluationError::ComponentNotPresent(TypeId::of::<F::Driver>()))?;
        Ok(F::field(driver.into_inner()))
    }

    fn evaluator_id(&self) -> EvaluatorId<'_> {
        EvaluatorId::Type(TypeId::of::<Self>())
    }
}

/// Adds `track` to `clip`, animating the field `F` on the entity whose `AnimationTargetId` is `target`.
pub fn add_driver_track<F: DriverField>(clip: &mut AnimationClip, target: AnimationTargetId, track: EasedTrack) {
    clip.add_curve_to_target(target, AnimatableCurve::new(FieldChannel::<F>::default(), track));
}
