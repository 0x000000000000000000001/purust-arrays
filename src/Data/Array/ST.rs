// A mutable STArray cell owns its backing `Vec<T>` directly on the hot path so
// push/poke/peek/pop/sort mutate in place with zero PerceusPtr indirection or
// atomic refcount checks. `Shared*` variants exist only for O(1) zero-copy
// `unsafeThaw` of shared immutable arrays and O(1) aliased `unsafeFreeze`,
// promoting lazily to owned `Vec<T>` on first mutation.
pub enum PurustSTBuf {
    Empty,
    Int32s(Vec<i32>),
    Ints(Vec<i64>),
    Numbers(Vec<f64>),
    Bools(Vec<bool>),
    Boxed(Vec<crate::UnknownType>),
    SharedInt32s(perceus_ptr::PerceusPtr<Vec<i32>>),
    SharedInts(perceus_ptr::PerceusPtr<Vec<i64>>),
    SharedNumbers(perceus_ptr::PerceusPtr<Vec<f64>>),
    SharedBoxed(perceus_ptr::PerceusPtr<Vec<crate::UnknownType>>),
}

impl PurustSTBuf {
    #[inline]
    fn from_boxed_slice(slice: &[crate::UnknownType]) -> PurustSTBuf {
        let Some(first) = slice.first() else {
            return PurustSTBuf::Empty;
        };
        match first.resolve() {
            crate::Value::Int(_) => {
                let mut out32 = Vec::with_capacity(slice.len());
                let mut all_i32 = true;
                for item in slice {
                    if let crate::Value::Int(n) = item.resolve() {
                        if let Ok(n32) = i32::try_from(*n) {
                            out32.push(n32);
                        } else {
                            all_i32 = false;
                            break;
                        }
                    } else {
                        all_i32 = false;
                        break;
                    }
                }
                if all_i32 { return PurustSTBuf::Int32s(out32); }
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Int(n) = item.resolve() {
                        out.push(*n);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Ints(out); }
            }
            crate::Value::Number(_) => {
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Number(x) = item.resolve() {
                        out.push(*x);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Numbers(out); }
            }
            crate::Value::Bool(_) => {
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Bool(b) = item.resolve() {
                        out.push(*b);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Bools(out); }
            }
            _ => {}
        }
        PurustSTBuf::Boxed(slice.to_vec())
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        match self {
            PurustSTBuf::Empty => 0,
            PurustSTBuf::Int32s(v) => v.len(),
            PurustSTBuf::Ints(v) => v.len(),
            PurustSTBuf::Numbers(v) => v.len(),
            PurustSTBuf::Bools(v) => v.len(),
            PurustSTBuf::Boxed(v) => v.len(),
            PurustSTBuf::SharedInt32s(v) => v.len(),
            PurustSTBuf::SharedInts(v) => v.len(),
            PurustSTBuf::SharedNumbers(v) => v.len(),
            PurustSTBuf::SharedBoxed(v) => v.len(),
        }
    }

    #[cold]
    #[inline(never)]
    fn materialize_owned_int32s(&mut self) -> &mut Vec<i32> {
        let prev = std::mem::replace(self, PurustSTBuf::Empty);
        let owned = match prev {
            PurustSTBuf::SharedInt32s(p) => perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()),
            PurustSTBuf::Int32s(v) => v,
            _ => unreachable!(),
        };
        *self = PurustSTBuf::Int32s(owned);
        match self {
            PurustSTBuf::Int32s(v) => v,
            _ => unreachable!(),
        }
    }

    #[cold]
    #[inline(never)]
    fn materialize_owned_ints(&mut self) -> &mut Vec<i64> {
        let prev = std::mem::replace(self, PurustSTBuf::Empty);
        let owned = match prev {
            PurustSTBuf::SharedInts(p) => perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()),
            PurustSTBuf::Ints(v) => v,
            _ => unreachable!(),
        };
        *self = PurustSTBuf::Ints(owned);
        match self {
            PurustSTBuf::Ints(v) => v,
            _ => unreachable!(),
        }
    }

    #[cold]
    #[inline(never)]
    fn materialize_owned_numbers(&mut self) -> &mut Vec<f64> {
        let prev = std::mem::replace(self, PurustSTBuf::Empty);
        let owned = match prev {
            PurustSTBuf::SharedNumbers(p) => perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()),
            PurustSTBuf::Numbers(v) => v,
            _ => unreachable!(),
        };
        *self = PurustSTBuf::Numbers(owned);
        match self {
            PurustSTBuf::Numbers(v) => v,
            _ => unreachable!(),
        }
    }

    #[cold]
    #[inline(never)]
    fn materialize_owned_boxed(&mut self) -> &mut Vec<crate::UnknownType> {
        let prev = std::mem::replace(self, PurustSTBuf::Empty);
        let owned = match prev {
            PurustSTBuf::SharedBoxed(p) => perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()),
            PurustSTBuf::Boxed(v) => v,
            _ => unreachable!(),
        };
        *self = PurustSTBuf::Boxed(owned);
        match self {
            PurustSTBuf::Boxed(v) => v,
            _ => unreachable!(),
        }
    }

    #[inline(always)]
    pub fn as_slice_int32s(&self) -> Option<&[i32]> {
        match self {
            PurustSTBuf::Empty => Some(&[][..]),
            PurustSTBuf::Int32s(v) => Some(v.as_slice()),
            PurustSTBuf::SharedInt32s(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn as_slice_numbers(&self) -> Option<&[f64]> {
        match self {
            PurustSTBuf::Empty => Some(&[][..]),
            PurustSTBuf::Numbers(v) => Some(v.as_slice()),
            PurustSTBuf::SharedNumbers(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn as_slice_bools(&self) -> Option<&[bool]> {
        match self {
            PurustSTBuf::Empty => Some(&[][..]),
            PurustSTBuf::Bools(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn as_slice_boxed(&self) -> Option<&[crate::UnknownType]> {
        match self {
            PurustSTBuf::Empty => Some(&[][..]),
            PurustSTBuf::Boxed(v) => Some(v.as_slice()),
            PurustSTBuf::SharedBoxed(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn ensure_mut_int32s(&mut self) -> Option<&mut Vec<i32>> {
        if matches!(self, PurustSTBuf::Empty) {
            *self = PurustSTBuf::Int32s(Vec::new());
        } else if matches!(self, PurustSTBuf::SharedInt32s(_)) {
            return Some(self.materialize_owned_int32s());
        }
        match self {
            PurustSTBuf::Int32s(v) => Some(v),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn ensure_mut_numbers(&mut self) -> Option<&mut Vec<f64>> {
        if matches!(self, PurustSTBuf::Empty) {
            *self = PurustSTBuf::Numbers(Vec::new());
        } else if matches!(self, PurustSTBuf::SharedNumbers(_)) {
            return Some(self.materialize_owned_numbers());
        }
        match self {
            PurustSTBuf::Numbers(v) => Some(v),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn ensure_mut_bools(&mut self) -> Option<&mut Vec<bool>> {
        if matches!(self, PurustSTBuf::Empty) {
            *self = PurustSTBuf::Bools(Vec::new());
        }
        match self {
            PurustSTBuf::Bools(v) => Some(v),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn ensure_mut_boxed(&mut self) -> Option<&mut Vec<crate::UnknownType>> {
        if matches!(self, PurustSTBuf::Empty) {
            *self = PurustSTBuf::Boxed(Vec::new());
        } else if matches!(self, PurustSTBuf::SharedBoxed(_)) {
            return Some(self.materialize_owned_boxed());
        }
        match self {
            PurustSTBuf::Boxed(v) => Some(v),
            _ => None,
        }
    }

    #[cold]
    #[inline(never)]
    fn promote_i32_to_i64(&mut self) -> &mut Vec<i64> {
        let widened: Vec<i64> = match self {
            PurustSTBuf::Int32s(v) => v.iter().map(|&x| x as i64).collect(),
            PurustSTBuf::SharedInt32s(v) => v.iter().map(|&x| x as i64).collect(),
            _ => unreachable!(),
        };
        *self = PurustSTBuf::Ints(widened);
        match self {
            PurustSTBuf::Ints(v) => v,
            _ => unreachable!(),
        }
    }

    #[cold]
    #[inline(never)]
    fn to_boxed(&mut self) -> &mut Vec<crate::UnknownType> {
        match self {
            PurustSTBuf::Empty => {
                *self = PurustSTBuf::Boxed(Vec::new());
            }
            PurustSTBuf::Int32s(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x as i64)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::SharedInt32s(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x as i64)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::Ints(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::SharedInts(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::Numbers(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Number(x)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::SharedNumbers(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Number(x)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::Bools(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Bool(x)).collect();
                *self = PurustSTBuf::Boxed(boxed);
            }
            PurustSTBuf::SharedBoxed(_) => {
                return self.materialize_owned_boxed();
            }
            PurustSTBuf::Boxed(_) => {}
        }
        match self {
            PurustSTBuf::Boxed(v) => v,
            _ => unreachable!(),
        }
    }

    #[inline]
    fn unsafe_freeze_shared(&mut self) -> crate::UnknownType {
        match self {
            PurustSTBuf::Empty => crate::Value::EmptyArray,
            PurustSTBuf::Int32s(v) => {
                if v.is_empty() {
                    crate::Value::EmptyArray
                } else {
                    let p = perceus_ptr::PerceusPtr::new(std::mem::take(v));
                    *self = PurustSTBuf::SharedInt32s(p.clone());
                    crate::Value::Int32Array(p)
                }
            }
            PurustSTBuf::Ints(v) => {
                if v.is_empty() {
                    crate::Value::EmptyArray
                } else {
                    let p = perceus_ptr::PerceusPtr::new(std::mem::take(v));
                    *self = PurustSTBuf::SharedInts(p.clone());
                    crate::Value::IntArray(p)
                }
            }
            PurustSTBuf::Numbers(v) => {
                if v.is_empty() {
                    crate::Value::EmptyArray
                } else {
                    let p = perceus_ptr::PerceusPtr::new(std::mem::take(v));
                    *self = PurustSTBuf::SharedNumbers(p.clone());
                    crate::Value::NumberArray(p)
                }
            }
            PurustSTBuf::Bools(v) => crate::mk_array(v.iter().map(|&b| crate::Value::Bool(b)).collect()),
            PurustSTBuf::Boxed(v) => {
                if v.is_empty() {
                    crate::Value::EmptyArray
                } else {
                    let p = perceus_ptr::PerceusPtr::new(std::mem::take(v));
                    *self = PurustSTBuf::SharedBoxed(p.clone());
                    crate::Value::Array(p)
                }
            }
            PurustSTBuf::SharedInt32s(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::Int32Array(v.clone()) },
            PurustSTBuf::SharedInts(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::IntArray(v.clone()) },
            PurustSTBuf::SharedNumbers(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::NumberArray(v.clone()) },
            PurustSTBuf::SharedBoxed(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::Array(v.clone()) },
        }
    }

    #[inline(always)]
    pub fn get(&self, index: usize) -> Option<crate::UnknownType> {
        match self {
            PurustSTBuf::Empty => None,
            PurustSTBuf::Int32s(v) => v.get(index).map(|&x| crate::Value::Int(x as i64)),
            PurustSTBuf::Ints(v) => v.get(index).map(|&x| crate::Value::Int(x)),
            PurustSTBuf::Numbers(v) => v.get(index).map(|&x| crate::Value::Number(x)),
            PurustSTBuf::Bools(v) => v.get(index).map(|&x| crate::Value::Bool(x)),
            PurustSTBuf::Boxed(v) => v.get(index).cloned(),
            PurustSTBuf::SharedInt32s(v) => v.get(index).map(|&x| crate::Value::Int(x as i64)),
            PurustSTBuf::SharedInts(v) => v.get(index).map(|&x| crate::Value::Int(x)),
            PurustSTBuf::SharedNumbers(v) => v.get(index).map(|&x| crate::Value::Number(x)),
            PurustSTBuf::SharedBoxed(v) => v.get(index).cloned(),
        }
    }

    #[inline(always)]
    pub fn set(&mut self, index: usize, value: crate::UnknownType) -> bool {
        if index >= self.len() {
            return false;
        }
        match self {
            PurustSTBuf::Empty => false,
            PurustSTBuf::Int32s(v) => {
                if let crate::Value::Int(n) = value {
                    if let Ok(n32) = i32::try_from(n) {
                        v[index] = n32;
                        return true;
                    }
                    self.promote_i32_to_i64()[index] = n;
                    return true;
                }
                self.to_boxed()[index] = value;
                true
            }
            PurustSTBuf::Ints(v) => {
                if let crate::Value::Int(n) = value {
                    v[index] = n;
                    return true;
                }
                self.to_boxed()[index] = value;
                true
            }
            PurustSTBuf::Numbers(v) => {
                if let crate::Value::Number(x) = value {
                    v[index] = x;
                    return true;
                }
                self.to_boxed()[index] = value;
                true
            }
            PurustSTBuf::Bools(v) => {
                if let crate::Value::Bool(b) = value {
                    v[index] = b;
                    return true;
                }
                self.to_boxed()[index] = value;
                true
            }
            PurustSTBuf::Boxed(v) => {
                v[index] = value;
                true
            }
            PurustSTBuf::SharedInt32s(_) => {
                self.materialize_owned_int32s();
                self.set(index, value)
            }
            PurustSTBuf::SharedInts(_) => {
                self.materialize_owned_ints();
                self.set(index, value)
            }
            PurustSTBuf::SharedNumbers(_) => {
                self.materialize_owned_numbers();
                self.set(index, value)
            }
            PurustSTBuf::SharedBoxed(_) => {
                self.materialize_owned_boxed()[index] = value;
                true
            }
        }
    }
}

pub struct PurustSTArray(perceus_ptr::STCell<PurustSTBuf>);

impl purust_core::PurustFreeze for PurustSTArray {}

impl PurustSTArray {
    #[inline(always)]
    pub fn lock(&self) -> perceus_ptr::STCellGuard<'_, PurustSTBuf> {
        self.0.lock()
    }
}

#[inline(always)]
pub fn purust_st_array(value: &crate::UnknownType) -> &PurustSTArray {
    value.unwrap_class::<PurustSTArray>()
}

#[inline(always)]
fn purust_st_array_box(buf: PurustSTBuf) -> crate::UnknownType {
    crate::Value::FastPerceus(purust_core::PurustPerceus::from_perceus(
        perceus_ptr::PerceusPtr::new(PurustSTArray(perceus_ptr::STCell::new(buf))),
    ))
}

fn purust_st_array_removed(
    just: crate::UnknownType,
    nothing: crate::UnknownType,
    value: Option<crate::UnknownType>,
) -> crate::UnknownType {
    match value {
        Some(value) => just.unwrap_func1()(value),
        None => nothing,
    }
}

#[inline]
pub fn Data_Array_ST_new_now() -> crate::UnknownType {
    purust_st_array_box(PurustSTBuf::Empty)
}

pub fn Data_Array_ST_new() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|_| Data_Array_ST_new_now()))
}

#[inline]
pub fn Data_Array_ST_unsafeFreeze_now(array: crate::UnknownType) -> crate::UnknownType {
    let mut array = std::mem::ManuallyDrop::new(array);
    if let crate::Value::FastPerceus(fp) = &mut *array {
        let fp = unsafe { std::ptr::read(fp) };
        if let Ok(ptr) = fp.into_perceus::<PurustSTArray>() {
            if ptr.is_unique() {
                let mut buf = ptr.lock();
                return match std::mem::replace(&mut *buf, PurustSTBuf::Empty) {
                    PurustSTBuf::Empty => crate::Value::EmptyArray,
                    PurustSTBuf::Int32s(v) => crate::mk_int32_array(v),
                    PurustSTBuf::Ints(v) => crate::mk_int_array(v),
                    PurustSTBuf::Numbers(v) => crate::mk_number_array(v),
                    PurustSTBuf::Bools(v) => crate::mk_array(v.into_iter().map(crate::Value::Bool).collect()),
                    PurustSTBuf::Boxed(v) => crate::mk_array(v),
                    PurustSTBuf::SharedInt32s(p) => if p.is_empty() { crate::Value::EmptyArray } else { crate::Value::Int32Array(p) },
                    PurustSTBuf::SharedInts(p) => if p.is_empty() { crate::Value::EmptyArray } else { crate::Value::IntArray(p) },
                    PurustSTBuf::SharedNumbers(p) => if p.is_empty() { crate::Value::EmptyArray } else { crate::Value::NumberArray(p) },
                    PurustSTBuf::SharedBoxed(p) => if p.is_empty() { crate::Value::EmptyArray } else { crate::Value::Array(p) },
                };
            }
            return ptr.lock().unsafe_freeze_shared();
        }
        panic!("expected PurustSTArray");
    }
    let array = std::mem::ManuallyDrop::into_inner(array);
    let out = purust_st_array(&array).lock().unsafe_freeze_shared();
    out
}

pub fn Data_Array_ST_unsafeFreezeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_unsafeFreeze_now))
}

#[inline]
pub fn Data_Array_ST_unsafeThaw_now(array: crate::UnknownType) -> crate::UnknownType {
    let mut array = std::mem::ManuallyDrop::new(array);
    let buf = match &mut *array {
        crate::Value::EmptyArray => PurustSTBuf::Empty,
        crate::Value::Int32Array(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::SharedInt32s(v.clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::IntArray(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Ints(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::SharedInts(v.clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::NumberArray(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::SharedNumbers(v.clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::Array(v) => {
            let slice = v.as_slice();
            match slice.first().map(|x| x.resolve()) {
                None => { drop(std::mem::ManuallyDrop::into_inner(array)); PurustSTBuf::Empty }
                Some(crate::Value::Int(_)) | Some(crate::Value::Number(_)) | Some(crate::Value::Bool(_)) => {
                    let out = PurustSTBuf::from_boxed_slice(slice);
                    drop(std::mem::ManuallyDrop::into_inner(array));
                    out
                }
                _ => {
                    if v.is_unique() {
                        let p = unsafe { std::ptr::read(v) };
                        PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
                    } else {
                        let out = PurustSTBuf::SharedBoxed(v.clone());
                        drop(std::mem::ManuallyDrop::into_inner(array));
                        out
                    }
                }
            }
        }
        _ => {
            let other = std::mem::ManuallyDrop::into_inner(array);
            match other.resolve() {
                crate::Value::EmptyArray => PurustSTBuf::Empty,
                crate::Value::Int32Array(v) => PurustSTBuf::SharedInt32s(v.clone()),
                crate::Value::IntArray(v) => PurustSTBuf::SharedInts(v.clone()),
                crate::Value::NumberArray(v) => PurustSTBuf::SharedNumbers(v.clone()),
                crate::Value::Array(v) => PurustSTBuf::from_boxed_slice(v.as_slice()),
                _ => PurustSTBuf::from_boxed_slice(other.unwrap_array().as_slice()),
            }
        }
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_unsafeThawImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_unsafeThaw_now))
}

#[inline]
pub fn Data_Array_ST_freeze_now(array: crate::UnknownType) -> crate::UnknownType {
    match &*purust_st_array(&array).lock() {
        PurustSTBuf::Empty => crate::Value::EmptyArray,
        PurustSTBuf::Int32s(v) => crate::mk_int32_array(v.clone()),
        PurustSTBuf::Ints(v) => crate::mk_int_array(v.clone()),
        PurustSTBuf::Numbers(v) => crate::mk_number_array(v.clone()),
        PurustSTBuf::Bools(v) => crate::mk_array(v.iter().map(|&b| crate::Value::Bool(b)).collect()),
        PurustSTBuf::Boxed(v) => crate::mk_array(v.clone()),
        PurustSTBuf::SharedInt32s(v) => crate::mk_int32_array(v.as_ref().clone()),
        PurustSTBuf::SharedInts(v) => crate::mk_int_array(v.as_ref().clone()),
        PurustSTBuf::SharedNumbers(v) => crate::mk_number_array(v.as_ref().clone()),
        PurustSTBuf::SharedBoxed(v) => crate::mk_array(v.as_ref().clone()),
    }
}

pub fn Data_Array_ST_freezeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_freeze_now))
}

#[inline]
pub fn Data_Array_ST_thaw_now(array: crate::UnknownType) -> crate::UnknownType {
    let mut array = std::mem::ManuallyDrop::new(array);
    let buf = match &mut *array {
        crate::Value::EmptyArray => PurustSTBuf::Empty,
        crate::Value::Int32Array(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::Int32s(v.as_ref().clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::IntArray(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Ints(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::Ints(v.as_ref().clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::NumberArray(v) => {
            if v.is_unique() {
                let p = unsafe { std::ptr::read(v) };
                PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
            } else {
                let out = PurustSTBuf::Numbers(v.as_ref().clone());
                drop(std::mem::ManuallyDrop::into_inner(array));
                out
            }
        }
        crate::Value::Array(v) => {
            let slice = v.as_slice();
            match slice.first().map(|x| x.resolve()) {
                None => { drop(std::mem::ManuallyDrop::into_inner(array)); PurustSTBuf::Empty }
                Some(crate::Value::Int(_)) | Some(crate::Value::Number(_)) | Some(crate::Value::Bool(_)) => {
                    let out = PurustSTBuf::from_boxed_slice(slice);
                    drop(std::mem::ManuallyDrop::into_inner(array));
                    out
                }
                _ => {
                    if v.is_unique() {
                        let p = unsafe { std::ptr::read(v) };
                        PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::try_unwrap(p).unwrap_or_else(|p| p.as_ref().clone()))
                    } else {
                        let out = PurustSTBuf::Boxed(v.as_ref().clone());
                        drop(std::mem::ManuallyDrop::into_inner(array));
                        out
                    }
                }
            }
        }
        _ => {
            let other = std::mem::ManuallyDrop::into_inner(array);
            match other.resolve() {
                crate::Value::EmptyArray => PurustSTBuf::Empty,
                crate::Value::Int32Array(v) => PurustSTBuf::Int32s(v.as_ref().clone()),
                crate::Value::IntArray(v) => PurustSTBuf::Ints(v.as_ref().clone()),
                crate::Value::NumberArray(v) => PurustSTBuf::Numbers(v.as_ref().clone()),
                crate::Value::Array(v) => PurustSTBuf::from_boxed_slice(v.as_slice()),
                _ => PurustSTBuf::from_boxed_slice(other.unwrap_array().as_slice()),
            }
        }
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_thawImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_thaw_now))
}

#[inline]
pub fn Data_Array_ST_clone_now(array: crate::UnknownType) -> crate::UnknownType {
    let buf = match &*purust_st_array(&array).lock() {
        PurustSTBuf::Empty => PurustSTBuf::Empty,
        PurustSTBuf::Int32s(v) => PurustSTBuf::Int32s(v.clone()),
        PurustSTBuf::Ints(v) => PurustSTBuf::Ints(v.clone()),
        PurustSTBuf::Numbers(v) => PurustSTBuf::Numbers(v.clone()),
        PurustSTBuf::Bools(v) => PurustSTBuf::Bools(v.clone()),
        PurustSTBuf::Boxed(v) => PurustSTBuf::Boxed(v.clone()),
        PurustSTBuf::SharedInt32s(v) => PurustSTBuf::Int32s(v.as_ref().clone()),
        PurustSTBuf::SharedInts(v) => PurustSTBuf::Ints(v.as_ref().clone()),
        PurustSTBuf::SharedNumbers(v) => PurustSTBuf::Numbers(v.as_ref().clone()),
        PurustSTBuf::SharedBoxed(v) => PurustSTBuf::Boxed(v.as_ref().clone()),
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_cloneImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_clone_now))
}

#[inline]
pub fn Data_Array_ST_length_ref_now(array: &crate::UnknownType) -> crate::UnknownType {
    crate::mk_int(purust_st_array(array).lock().len() as i64)
}

#[inline]
pub fn Data_Array_ST_length_now(array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_length_ref_now(&array)
}

pub fn Data_Array_ST_lengthImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_length_now))
}

#[inline(always)]
pub fn Data_Array_ST_peek_now(index: i64, array: &crate::UnknownType) -> Option<crate::UnknownType> {
    usize::try_from(index).ok()
        .and_then(|index| purust_st_array(array).lock().get(index))
}

pub fn Data_Array_ST_peekImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Static(|just, nothing, index, array| {
        let value = Data_Array_ST_peek_now(index.unwrap_int(), &array);
        purust_st_array_removed(just, nothing, value)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_poke_ref_now(index: i64, value: crate::UnknownType, array: &crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(array);
    let mut buf = cell.lock();
    let Some(idx) = usize::try_from(index).ok().filter(|&i| i < buf.len()) else {
        return crate::Value::Bool(false);
    };
    crate::Value::Bool(buf.set(idx, value))
}

#[inline]
pub fn Data_Array_ST_poke_now(index: i64, value: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_poke_ref_now(index, value, &array)
}

pub fn Data_Array_ST_pokeImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|index, value, array| {
        Data_Array_ST_poke_ref_now(index.unwrap_int(), value, &array)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_pop_now(array: &crate::UnknownType) -> Option<crate::UnknownType> {
    let cell = purust_st_array(array);
    let mut buf = cell.lock();
    match &mut *buf {
        PurustSTBuf::Empty => None,
        PurustSTBuf::Int32s(v) => v.pop().map(|x| crate::Value::Int(x as i64)),
        PurustSTBuf::Ints(v) => v.pop().map(crate::Value::Int),
        PurustSTBuf::Numbers(v) => v.pop().map(crate::Value::Number),
        PurustSTBuf::Bools(v) => v.pop().map(crate::Value::Bool),
        PurustSTBuf::Boxed(v) => v.pop(),
        PurustSTBuf::SharedInt32s(_) => buf.materialize_owned_int32s().pop().map(|x| crate::Value::Int(x as i64)),
        PurustSTBuf::SharedInts(_) => buf.materialize_owned_ints().pop().map(crate::Value::Int),
        PurustSTBuf::SharedNumbers(_) => buf.materialize_owned_numbers().pop().map(crate::Value::Number),
        PurustSTBuf::SharedBoxed(_) => buf.materialize_owned_boxed().pop(),
    }
}

pub fn Data_Array_ST_popImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|just, nothing, array| {
        let value = Data_Array_ST_pop_now(&array);
        purust_st_array_removed(just, nothing, value)
    }))
}

pub fn Data_Array_ST_shiftImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|just, nothing, array| {
        let cell = purust_st_array(&array);
        let value = {
            let mut buf = cell.lock();
            match &mut *buf {
                PurustSTBuf::Empty => None,
                PurustSTBuf::Int32s(v) => if v.is_empty() { None } else { Some(crate::Value::Int(v.remove(0) as i64)) },
                PurustSTBuf::Ints(v) => if v.is_empty() { None } else { Some(crate::Value::Int(v.remove(0))) },
                PurustSTBuf::Numbers(v) => if v.is_empty() { None } else { Some(crate::Value::Number(v.remove(0))) },
                PurustSTBuf::Bools(v) => if v.is_empty() { None } else { Some(crate::Value::Bool(v.remove(0))) },
                PurustSTBuf::Boxed(v) => if v.is_empty() { None } else { Some(v.remove(0)) },
                PurustSTBuf::SharedInt32s(v) => if v.is_empty() { None } else { Some(crate::Value::Int(buf.materialize_owned_int32s().remove(0) as i64)) },
                PurustSTBuf::SharedInts(v) => if v.is_empty() { None } else { Some(crate::Value::Int(buf.materialize_owned_ints().remove(0))) },
                PurustSTBuf::SharedNumbers(v) => if v.is_empty() { None } else { Some(crate::Value::Number(buf.materialize_owned_numbers().remove(0))) },
                PurustSTBuf::SharedBoxed(v) => if v.is_empty() { None } else { Some(buf.materialize_owned_boxed().remove(0)) },
            }
        };
        purust_st_array_removed(just, nothing, value)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_push_ref_now(value: crate::UnknownType, array: &crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(array);
    let mut buf = cell.lock();
    let len = match &mut *buf {
        PurustSTBuf::Empty => match value {
            crate::Value::Int(n) => {
                if let Ok(n32) = i32::try_from(n) {
                    let mut v = Vec::with_capacity(16);
                    v.push(n32);
                    *buf = PurustSTBuf::Int32s(v);
                } else {
                    let mut v = Vec::with_capacity(8);
                    v.push(n);
                    *buf = PurustSTBuf::Ints(v);
                }
                1
            }
            crate::Value::Number(x) => {
                let mut v = Vec::with_capacity(8);
                v.push(x);
                *buf = PurustSTBuf::Numbers(v);
                1
            }
            crate::Value::Bool(b) => {
                let mut v = Vec::with_capacity(16);
                v.push(b);
                *buf = PurustSTBuf::Bools(v);
                1
            }
            other => {
                let mut v = Vec::with_capacity(8);
                v.push(other);
                *buf = PurustSTBuf::Boxed(v);
                1
            }
        },
        PurustSTBuf::Int32s(v) => {
            if let crate::Value::Int(n) = value {
                if let Ok(n32) = i32::try_from(n) {
                    v.push(n32);
                    v.len()
                } else {
                    let wide = buf.promote_i32_to_i64();
                    wide.push(n);
                    wide.len()
                }
            } else {
                let boxed = buf.to_boxed();
                boxed.push(value);
                boxed.len()
            }
        }
        PurustSTBuf::Ints(v) => {
            if let crate::Value::Int(n) = value {
                v.push(n);
                v.len()
            } else {
                let boxed = buf.to_boxed();
                boxed.push(value);
                boxed.len()
            }
        }
        PurustSTBuf::Numbers(v) => {
            if let crate::Value::Number(x) = value {
                v.push(x);
                v.len()
            } else {
                let boxed = buf.to_boxed();
                boxed.push(value);
                boxed.len()
            }
        }
        PurustSTBuf::Bools(v) => {
            if let crate::Value::Bool(b) = value {
                v.push(b);
                v.len()
            } else {
                let boxed = buf.to_boxed();
                boxed.push(value);
                boxed.len()
            }
        }
        PurustSTBuf::Boxed(v) => {
            v.push(value);
            v.len()
        }
        PurustSTBuf::SharedInt32s(_) => {
            buf.materialize_owned_int32s();
            drop(buf);
            return Data_Array_ST_push_ref_now(value, array);
        }
        PurustSTBuf::SharedInts(_) => {
            buf.materialize_owned_ints();
            drop(buf);
            return Data_Array_ST_push_ref_now(value, array);
        }
        PurustSTBuf::SharedNumbers(_) => {
            buf.materialize_owned_numbers();
            drop(buf);
            return Data_Array_ST_push_ref_now(value, array);
        }
        PurustSTBuf::SharedBoxed(_) => {
            let v = buf.materialize_owned_boxed();
            v.push(value);
            v.len()
        }
    };
    crate::mk_int(len as i64)
}

#[inline]
pub fn Data_Array_ST_push_now(value: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_push_ref_now(value, &array)
}

pub fn Data_Array_ST_pushImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(Data_Array_ST_push_now))
}

#[inline]
pub fn Data_Array_ST_pushAll_now(inserted: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    let mut buf = cell.lock();
    match (inserted.resolve(), &mut *buf) {
        (crate::Value::Int32Array(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Int32s(ins.as_ref().clone());
            return crate::mk_int(len as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::Int32s(v)) => {
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::SharedInt32s(_)) => {
            let v = buf.materialize_owned_int32s();
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::Ints(v)) => {
            v.extend(ins.iter().map(|&x| x as i64));
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::SharedInts(_)) => {
            let v = buf.materialize_owned_ints();
            v.extend(ins.iter().map(|&x| x as i64));
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::IntArray(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Ints(ins.as_ref().clone());
            return crate::mk_int(len as i64);
        }
        (crate::Value::IntArray(ins), PurustSTBuf::Ints(v)) => {
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::IntArray(ins), PurustSTBuf::SharedInts(_)) => {
            let v = buf.materialize_owned_ints();
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::NumberArray(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Numbers(ins.as_ref().clone());
            return crate::mk_int(len as i64);
        }
        (crate::Value::NumberArray(ins), PurustSTBuf::Numbers(v)) => {
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        (crate::Value::NumberArray(ins), PurustSTBuf::SharedNumbers(_)) => {
            let v = buf.materialize_owned_numbers();
            v.extend_from_slice(ins.as_slice());
            return crate::mk_int(v.len() as i64);
        }
        _ => {}
    }
    let inserted = inserted.unwrap_array();
    let boxed = buf.to_boxed();
    boxed.extend(inserted.iter().cloned());
    crate::mk_int(boxed.len() as i64)
}

pub fn Data_Array_ST_pushAllImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(Data_Array_ST_pushAll_now))
}

pub fn Data_Array_ST_unshiftAllImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(|inserted, array| {
        let cell = purust_st_array(&array);
        let mut buf = cell.lock();
        match (inserted.resolve(), &mut *buf) {
            (crate::Value::Int32Array(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Int32s(ins.as_ref().clone());
                return crate::mk_int(len as i64);
            }
            (crate::Value::Int32Array(ins), PurustSTBuf::Int32s(v)) => {
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            (crate::Value::Int32Array(ins), PurustSTBuf::SharedInt32s(_)) => {
                let v = buf.materialize_owned_int32s();
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            (crate::Value::IntArray(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Ints(ins.as_ref().clone());
                return crate::mk_int(len as i64);
            }
            (crate::Value::IntArray(ins), PurustSTBuf::Ints(v)) => {
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            (crate::Value::IntArray(ins), PurustSTBuf::SharedInts(_)) => {
                let v = buf.materialize_owned_ints();
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            (crate::Value::NumberArray(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Numbers(ins.as_ref().clone());
                return crate::mk_int(len as i64);
            }
            (crate::Value::NumberArray(ins), PurustSTBuf::Numbers(v)) => {
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            (crate::Value::NumberArray(ins), PurustSTBuf::SharedNumbers(_)) => {
                let v = buf.materialize_owned_numbers();
                v.splice(0..0, ins.iter().copied());
                return crate::mk_int(v.len() as i64);
            }
            _ => {}
        }
        let inserted = inserted.unwrap_array();
        let boxed = buf.to_boxed();
        boxed.splice(0..0, inserted.iter().cloned());
        crate::mk_int(boxed.len() as i64)
    }))
}

#[inline]
pub fn Data_Array_ST_splice_now(index: i64, count: i64, inserted: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    let mut buf = cell.lock();
    let length = buf.len();
    let start = if index < 0 {
        length.saturating_sub(index.unsigned_abs() as usize)
    } else {
        (index as usize).min(length)
    };
    let removed = (count.max(0) as usize).min(length - start);

    // Keep Int32Array / IntArray unboxed when splicing ints.
    if matches!(&*buf, PurustSTBuf::Int32s(_) | PurustSTBuf::SharedInt32s(_) | PurustSTBuf::Empty) {
        let all_i32: Option<Vec<i32>> = match inserted.resolve() {
            crate::Value::EmptyArray => Some(Vec::new()),
            crate::Value::Int32Array(ins) => Some(ins.as_ref().clone()),
            crate::Value::Array(ins) => {
                let mut tmp = Vec::with_capacity(ins.len());
                let mut ok = true;
                for item in ins.iter() {
                    if let crate::Value::Int(n) = item.resolve() {
                        if let Ok(n32) = i32::try_from(*n) {
                            tmp.push(n32);
                        } else {
                            ok = false;
                            break;
                        }
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { Some(tmp) } else { None }
            }
            _ => None,
        };
        if let Some(ins_ints) = all_i32 {
            match &mut *buf {
                PurustSTBuf::Empty => {
                    if !ins_ints.is_empty() {
                        *buf = PurustSTBuf::Int32s(ins_ints);
                    }
                    return crate::Value::EmptyArray;
                }
                PurustSTBuf::Int32s(v) => {
                    let result: Vec<i32> = v.splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int32_array(result);
                }
                PurustSTBuf::SharedInt32s(_) => {
                    let result: Vec<i32> = buf.materialize_owned_int32s().splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int32_array(result);
                }
                _ => unreachable!(),
            }
        }
    }
    if matches!(&*buf, PurustSTBuf::Ints(_) | PurustSTBuf::SharedInts(_) | PurustSTBuf::Empty) {
        let all_ints: Option<Vec<i64>> = match inserted.resolve() {
            crate::Value::EmptyArray => Some(Vec::new()),
            crate::Value::IntArray(ins) => Some(ins.as_ref().clone()),
            crate::Value::Array(ins) => {
                let mut tmp = Vec::with_capacity(ins.len());
                let mut ok = true;
                for item in ins.iter() {
                    if let crate::Value::Int(n) = item.resolve() {
                        tmp.push(*n);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { Some(tmp) } else { None }
            }
            _ => None,
        };
        if let Some(ins_ints) = all_ints {
            match &mut *buf {
                PurustSTBuf::Empty => {
                    if !ins_ints.is_empty() {
                        *buf = PurustSTBuf::Ints(ins_ints);
                    }
                    return crate::Value::EmptyArray;
                }
                PurustSTBuf::Ints(v) => {
                    let result: Vec<i64> = v.splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int_array(result);
                }
                PurustSTBuf::SharedInts(_) => {
                    let result: Vec<i64> = buf.materialize_owned_ints().splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int_array(result);
                }
                _ => unreachable!(),
            }
        }
    }

    let inserted = inserted.unwrap_array();
    let boxed = buf.to_boxed();
    let result = boxed.splice(start..start + removed, inserted.iter().cloned()).collect();
    crate::mk_array(result)
}

pub fn Data_Array_ST_spliceImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Static(|index, count, inserted, array| {
        Data_Array_ST_splice_now(index.unwrap_int(), count.unwrap_int(), inserted, array)
    }))
}

#[inline]
pub fn Data_Array_ST_sort_ints_asc_now(array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => v.sort_unstable(),
            PurustSTBuf::SharedInt32s(_) => buf.materialize_owned_int32s().sort_unstable(),
            PurustSTBuf::Ints(v) => v.sort_unstable(),
            PurustSTBuf::SharedInts(_) => buf.materialize_owned_ints().sort_unstable(),
            _ => buf.to_boxed().sort_by(|l, r| l.unwrap_int().cmp(&r.unwrap_int())),
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_ints_desc_now(array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => v.sort_unstable_by(|a, b| b.cmp(a)),
            PurustSTBuf::SharedInt32s(_) => buf.materialize_owned_int32s().sort_unstable_by(|a, b| b.cmp(a)),
            PurustSTBuf::Ints(v) => v.sort_unstable_by(|a, b| b.cmp(a)),
            PurustSTBuf::SharedInts(_) => buf.materialize_owned_ints().sort_unstable_by(|a, b| b.cmp(a)),
            _ => buf.to_boxed().sort_by(|l, r| r.unwrap_int().cmp(&l.unwrap_int())),
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_by_inline<F: FnMut(&crate::UnknownType, &crate::UnknownType) -> std::cmp::Ordering>(
    mut cmp: F,
    array: crate::UnknownType,
) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => {
                v.sort_by(|&l, &r| cmp(&crate::Value::Int(l as i64), &crate::Value::Int(r as i64)));
            }
            PurustSTBuf::SharedInt32s(_) => {
                buf.materialize_owned_int32s().sort_by(|&l, &r| cmp(&crate::Value::Int(l as i64), &crate::Value::Int(r as i64)));
            }
            PurustSTBuf::Ints(v) => {
                v.sort_by(|&l, &r| cmp(&crate::Value::Int(l), &crate::Value::Int(r)));
            }
            PurustSTBuf::SharedInts(_) => {
                buf.materialize_owned_ints().sort_by(|&l, &r| cmp(&crate::Value::Int(l), &crate::Value::Int(r)));
            }
            PurustSTBuf::Numbers(v) => {
                v.sort_by(|&l, &r| cmp(&crate::Value::Number(l), &crate::Value::Number(r)));
            }
            PurustSTBuf::SharedNumbers(_) => {
                buf.materialize_owned_numbers().sort_by(|&l, &r| cmp(&crate::Value::Number(l), &crate::Value::Number(r)));
            }
            PurustSTBuf::Bools(v) => {
                v.sort_by(|&l, &r| cmp(&crate::Value::Bool(l), &crate::Value::Bool(r)));
            }
            PurustSTBuf::Boxed(v) => {
                v.sort_by(|left, right| cmp(left, right));
            }
            PurustSTBuf::SharedBoxed(_) => {
                buf.materialize_owned_boxed().sort_by(|left, right| cmp(left, right));
            }
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_with_inline<
    K,
    KF: FnMut(&crate::UnknownType) -> K,
    CF: FnMut(&K, &K) -> std::cmp::Ordering,
>(
    mut key_fn: KF,
    mut cmp: CF,
    array: crate::UnknownType,
) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        let next = match &*buf {
            PurustSTBuf::Empty => None,
            PurustSTBuf::Int32s(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el as i64)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Int32s(out))
            }
            PurustSTBuf::SharedInt32s(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el as i64)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Int32s(out))
            }
            PurustSTBuf::Ints(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Ints(out))
            }
            PurustSTBuf::SharedInts(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Ints(out))
            }
            PurustSTBuf::Numbers(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Number(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Numbers(out))
            }
            PurustSTBuf::SharedNumbers(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Number(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Numbers(out))
            }
            PurustSTBuf::Bools(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Bool(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                Some(PurustSTBuf::Bools(out))
            }
            PurustSTBuf::Boxed(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, el) in slice.iter().enumerate() {
                    pairs.push((key_fn(el), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i].clone());
                }
                Some(PurustSTBuf::Boxed(out))
            }
            PurustSTBuf::SharedBoxed(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, el) in slice.iter().enumerate() {
                    pairs.push((key_fn(el), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i].clone());
                }
                Some(PurustSTBuf::Boxed(out))
            }
        };
        if let Some(updated) = next {
            *buf = updated;
        }
    }
    array
}

pub fn Data_Array_ST_sortByImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|compare, from_ordering, array| {
        let compare = compare.unwrap_func2();
        let from_ordering = from_ordering.unwrap_func1();
        let cell = purust_st_array(&array);
        {
            let mut buf = cell.lock();
            match &mut *buf {
                PurustSTBuf::Empty => {}
                PurustSTBuf::Int32s(v) => {
                    v.sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left as i64), crate::Value::Int(right as i64)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::SharedInt32s(_) => {
                    buf.materialize_owned_int32s().sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left as i64), crate::Value::Int(right as i64)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Ints(v) => {
                    v.sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left), crate::Value::Int(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::SharedInts(_) => {
                    buf.materialize_owned_ints().sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left), crate::Value::Int(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Numbers(v) => {
                    v.sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Number(left), crate::Value::Number(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::SharedNumbers(_) => {
                    buf.materialize_owned_numbers().sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Number(left), crate::Value::Number(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Bools(v) => {
                    v.sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Bool(left), crate::Value::Bool(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Boxed(v) => {
                    v.sort_by(|left, right| {
                        from_ordering(compare(left.clone(), right.clone()))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::SharedBoxed(_) => {
                    buf.materialize_owned_boxed().sort_by(|left, right| {
                        from_ordering(compare(left.clone(), right.clone()))
                            .unwrap_int().cmp(&0)
                    });
                }
            }
        }
        array
    }))
}

pub fn Data_Array_ST_toAssocArrayImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|array| {
        let guard = purust_st_array(&array).lock();
        let out: Vec<crate::UnknownType> = match &*guard {
            PurustSTBuf::Empty => Vec::new(),
            PurustSTBuf::Int32s(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value as i64)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::SharedInt32s(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value as i64)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Ints(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::SharedInts(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Numbers(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_number(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::SharedNumbers(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_number(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Bools(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_bool(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Boxed(values) => values.iter().enumerate().map(|(index, value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(value.clone()), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::SharedBoxed(values) => values.iter().enumerate().map(|(index, value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(value.clone()), ..Default::default()
                })
            }).collect(),
        };
        crate::mk_array(out)
    }))
}
